# Changelog

All notable changes to ethos-parser, newest first. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

**Thirteen versions are tagged, 0.55.0 through 0.67.0.** Eight of them carry binaries, and 0.67.0
makes nine once its release object is published. 0.55.0, 0.56.0 and 0.57.0 each ship the macOS
pair — `aarch64` and `x86_64` — on the repository's GitHub
Release ([`RELEASING.md`](docs/RELEASING.md) §8). **0.60.0 is the first built on every platform it
ships:** Linux, Windows and both macOS architectures, one fingerprint across four runners —
delivered, unfortunately, as the single `release-bundle.zip` its own notes tell a reader to unzip.
**0.61.0 is the first to ship those four as five separate assets** — the four archives and
`SHA256SUMS.txt`, published 2026-09-25 — so a consumer downloads one platform and the manifest
instead of all four; §8's amendment records why 0.60.0's shape could not be repaired, and 0.64.0,
0.65.0 and 0.66.0 ship the same five. From 0.66.0 each archive carries the recognizer and the assist
binary beside the engine. **0.62.0 and 0.63.0 have no release object**: each tag push built the four
archives and the manifest, neither was published, and 0.64.0 descends from both. **0.58.0 and 0.59.0
are tags with no release object**, and little is lost by that: 0.60.0 descends from both, so their
work is in the binaries above, and a reader who needs one of those two exactly builds it from its
tag under the pinned toolchain. Every earlier number is in-tree only. Nothing is on crates.io, npm
or PyPI.

**Every version moves `profile_sha256`**, because `parser_version` is a profile field — so artifacts
from two builds are correctly non-comparable even when nothing else changed. That is the mechanism
working, not a regression. Between releases `main` carries the next version's pre-release
(`X.Y.0-dev.1`, decision #33), so no build of it claims a released number.

Entries through 0.1.0 are grouped by **milestone** rather than by version, because a milestone was
the unit of work that had acceptance criteria. The per-slice reasoning behind each entry lives in the
milestone documents ([`05`](docs/history/05-MILESTONES.md), [`09`](docs/history/09-V1-MILESTONES.md),
[`11`](docs/history/11-V11-MILESTONES.md), [`13`](docs/history/13-V12-MILESTONES.md),
[`15`](docs/history/15-V2-MILESTONES.md)); this file records what changed.

---

## [0.68.0] — text no reader of the page can see is left out, and a box across the edge keeps its text

**A MINOR, because both projections changed and `ethos-parser-core` exports two items.** Decisions
#203, #204, #205, #206, #207, #208, #209, #210, #211, #214 and #215, on top of the `v0.67.0` line.

- **Text drawn with no part of it on its page is left out of Markdown and HTML**, counted under
  `off-page-text-not-projected-v1` (#203). The representation still keeps every such run with its
  text and its origin — D4-S5 measures them as before and no run is removed from `extract` — so
  this is a projection rule, not a reading one. `extract`'s BYTES do move, on two fixtures of the
  85 pinned: #204's new absence renames what `rotation-90` and `engine/heading-label-line` report,
  and `profile_sha256` becomes `sha256:e5f84e2c…` with the rule ids. `ProjectionOptions::keep_off_page`, and
  `markdown`/`html --keep-off-page`, read the file as drawn.
- **A box that merely crosses the page's edge keeps its text** (#204). `MeasuredOffPage` now means
  no part of the box is on the page, and the new `GeometryAbsence::MeasuredAcrossPageEdge` names a
  box the edge cuts, part of which a reader sees. Both stay absences, because the grounding schema
  admits neither; what the new variant carries is that a reader sees some of it.
- **New exports**: `MARKDOWN_RULE_BLOCKS_V21` and `HTML_RULE_BLOCKS_V21`. There is no `V20` — that
  id existed only inside the branch that became #204, so no published release carries it — only
  that branch's own measurement builds ever wrote it.
- **BREAKING — shape: representation `0.9.0` → `0.10.0`, and a `0.9.0` record is refused.** #204
  split an existing `GeometryAbsence` value rather than adding beside it, so the same value means
  something different either side of the line. A `0.9.0` record gives a box the page's edge merely
  cuts `MeasuredOffPage`, which this build's projection leaves out: reading one back turned **598
  source characters into 114** on `fixtures/engine/heading-label-line`, silently and with exit 0.
  It now exits 2 with the named refusal instead. Every `representation_sha256` moves, and both
  SDKs declare the new shape. No rule id moves with it, and the Markdown, HTML and elements shapes
  do not — none gained a field. **Stored `extract` output from 0.67.0 or earlier must be
  regenerated**; the engine cannot read it, and could not have detected the difference if it
  tried, because `geometry` sits outside `representation_c14n_sha256`.
- **`--drop-hidden` keeps the text layer of a scan set on its page through a turned matrix**
  (#205). A scanner's deskew turns the page image a fraction of a degree; the record gives a
  turned picture no rectangle and lists no run inside it, so the scan test of 0.66.0 could not
  fire, and the option took the whole text layer off five scanned pages of ParseBench and
  ParseBench-2. A run flagged only as drawn invisible, under a point or not, now also stays on a
  page holding a picture whose place the record does not state: it may be that picture's words,
  and the option leaves out only what it can say is unseen. What that gives up: on such a page
  every such run stays, under the picture or not, and inside a small placed picture too. The
  half-page test is computed in 128 bits, where a page a hundred million points a side wrapped
  it. Default Markdown and HTML and `extract` do not move — byte-identical, old build against
  new, on 6,545 benchmark PDFs — and no rule id, shape or profile field does. With the option,
  ParseBench content faithfulness goes 0.674397 → 0.675155 (0.675253 without it) and the
  ParseBench-2 score 0.560918 → 0.561326 (0.561179 without it).
- **Markdown and HTML count the flagged runs `--drop-hidden` would leave out** (#206). Without
  the option that text was written and the artifact did not say so.
  `coverage.structural_erasures` now holds `flagged-runs-written-v1`: the runs written that the
  option would leave out, each counted once, present only where there is one. No byte of the
  text moves: default Markdown and HTML text, `extract` and both `--drop-hidden` artifacts are
  byte-identical, old build against new, on 6,545 benchmark PDFs, and the new entry is the only
  difference in the artifact JSON, on 186 of them. It counts runs, not characters, and its
  absence is no clean bill: text can be hidden in a way that leaves no finding, and a flagged
  run the option keeps, a scan's text layer for one, is written and not counted. No rule id,
  shape or profile field moves, so an earlier build of `main` writes other artifact JSON under
  `markdown-blocks-v21` and `html-blocks-v21` where the count is not zero; output kept from one
  is re-run.
- **`--drop-hidden` no longer costs the square of the pictures on a page** (#206). Its scan test
  runs on every default projection now, so it sums their area in one sweep: with the option, a
  page of 60,000 pictures goes from 8.8 s to 0.27 s, its output unchanged.
- **MCP's `markdown` tool takes `drop_hidden`** (#206), an optional boolean. With it the text is
  what `ethos-parser markdown --drop-hidden` prints, and the summary counts what was left out;
  without it the text is as before, and the summary names `flagged-runs-written-v1` where there
  is a run to count. A value that is no boolean is refused, not read as `false`. The SDKs wrap
  no `markdown` and gain nothing.
- **Deleted text no longer comes back past a comment or a blank line by the trailer** (#207).
  Since 0.62.0 a file whose later revision deleted an object `lopdf` still loads is refused, and
  the check stopped, without a word, at a cross-reference section it could not read:
  `%iText-5.5.5` behind the trailer, or a blank line before it, was enough, and the deleted note
  was extracted, exit 0. Such a section is now read as `lopdf` reads it, and one that still is
  not read refuses the file. Three more ways back are closed: a table that frees an object and
  repeats the `/XRefStm` that lists it, as MuPDF writes; an object left in an object stream that no
  section lists; and a newer copy `lopdf` cannot read, for which the older one in an object stream
  stood.
- **Text a redaction replaced no longer comes back in a file Quartz wrote** (#207). Such a file
  often has cross-reference rows in use at byte 0, and `lopdf` loads the file's first object from
  them, over the copy a later revision put in its place. Of 23 files of a web crawl with such rows,
  21 have a word on page 1 to redact: removed with MuPDF and saved as an update, it was still
  extracted from all 21, and is from none now.
- **What an earlier hybrid revision stores is read** (#207). A hybrid file lists its compressed
  objects in a stream its trailer's `/XRefStm` names, and `lopdf` reads the newest section's stream
  alone, so signing or editing a file Word saved hid them: most such files were refused over a
  missing `/StructTreeRoot`, and a hidden annotation was lost without a word. Encrypted ones read
  too. Where a later trailer repeats the key, what its stream lists outranks an update in between,
  as qpdf, MuPDF, pdfium and pdf.js read it, so text that update added is no longer extracted.
  `overlay` and `tag` no longer copy an `/XRefStm`; a copy an earlier build wrote with one that
  points nowhere is now refused, and is written again from its source.
- **A `/Contents` or `/ToUnicode` whose `/Length` is wrong is refused** (#207). `lopdf` loads such
  a stream as its bare dictionary, or, where the length is stored where it cannot follow it at once,
  with as many bytes as it says: the page read as blank or cut short, `complete`, and the font's
  codes as letters its own map denies. A lost page is declared as `page-not-read`, as any other. A
  `/CIDToGIDMap` not read is no longer taken for the identity.
- **A few hundred bytes of PDF no longer abort the process** (#208). `lopdf` resolves an indirect
  `/Length` while it reads the stream, and follows one that leads back to itself through an object
  stream until the stack overflows, which no caller can catch: 428 bytes were enough to end
  `ethos-parser`, or any process that links the crate. Every such chain is now followed first, and
  one through more than 16 objects refuses the file, `malformed`, exit 2. A file needs two at
  most. The cross-reference sections are now read before `lopdf` loads the file, so where one
  cannot be read the message names it, where it was `lopdf`'s "invalid file trailer". Such a file
  still exits 2, but its error code can change: a locked one was `encrypted` and is `malformed`. A
  name inside a comment no longer costs the square of the file at open: 300 KB of `/W%` took 6 s
  and takes 0.01 s.
- **A small PDF no longer takes gigabytes to open** (#209). `lopdf` keeps a copy of an object for
  every cross-reference row that leads to it, and unpacks every object stream, so a file of 1 KB
  could take 3 GB and one of 64 KB 5 GB, most of them then read, exit 0. What opening a file reads
  is now counted before it is read, and held to 1 MiB and 32 times the file; past that it is refused
  as `resource_limit`, exit 2. Those files now take 3 to 14 MB. The most any of 7,199 files of the
  corpora and fixtures here needs is 7.9 times its size. A PNG predictor row above 1 MiB, where the
  widest of those files has 15.5 KB, is not decoded: 385 bytes took 2 GB. Rows in use at byte 0,
  which Quartz writes, refuse no file however many there are.
- **An object stream gives only the objects a section lists in it** (#209). A copy it holds of an
  object a section places elsewhere was read for that object where the listed one did not load;
  such a damaged file is now refused, as it is where no copy is left. Where the listed one loads, it
  stands, as before. An object stream whose own `/Length` resolves late is read, where the
  file was refused.
- **A stream of an encrypted file whose `/Length` leads nowhere is refused** (#209). Its data was
  looked for from the start of the file instead of where the object is, so another stream's
  `endstream` could stand there, and the stream was read empty, exit 0. One that is empty reads, as
  in a file that is not encrypted. One whose data, found once an object stream gives its
  `/Length`, does not decrypt is refused, where it was read as what it says; 0.67.0 does that too.
- **A page's operands can no longer take gigabytes** (#210). The page ceiling counted operations,
  and one operation may carry millions of operands: 54 KB of empty arrays took 5.8 GB, and 52 KB
  of `TJ` strings 1.7 GB, exit 0. Each number, name, bracket, dictionary delimiter and key is now
  counted as the content is read, before `lopdf` builds any of it, and a string counts four. A page
  costs the more of its operations and an eighth of those tokens, a form its own each time it
  runs, and past 1,048,576 the page is refused as `resource_limit`, exit 2, as one of too many
  operations was. Those files now take under 140 MB. The densest page of 7,209 PDFs of the corpora
  and fixtures here holds 1,916,015 tokens, under a quarter of what a page may. The refusal reads
  `content operations on page N, or operand tokens / 8`, where it ended at `page N`. An inline
  image keeps only the six entries read to size it, so a dictionary of millions no longer holds
  1.5 GB before it is refused. A dense page left for the pass that reads such pages alone is
  charged to the document's budget once, where it was charged twice and could refuse the file. A
  page that fails as it runs is charged too, its forms' runs with it, and content that fails as it
  is read, a page's or a form's, is charged the bytes it decoded to and, once tokenised, what it
  cost. Such content was never charged, so 400 pages sharing one 4 MB stream that ends in a byte the
  tokeniser refuses were read in 45 s, exit 0; they are now refused as `resource_limit`. Content
  left for that pass now counts toward the document's byte ceiling as it is left, beside what pages
  charge, and that pass stops at the first page that refuses the file: 300 pages sharing one 16 MB
  stream were read for 23 s, in 1.7 GB, before being refused, and 300 sharing one 2 MB stream past
  the page ceiling for 16 s; both are refused in under 1 s. A file refused either way may now name
  another ceiling than it did. A form that page read whole before another pushed it into that pass
  is charged once, when the page is read alone, not also as it is left.
- **The text a page shows costs operations, and what a document's pages keep is bounded by its
  file's size** (#211). A string is one operand however long, so #210's count saw nothing of what a
  page shows, and each run copies its font's name: one string of 3 MB set a glyph a run took 4 GB,
  and 100,000 runs each carrying a font name of 64 KB, a code whose `ToUnicode` entry is 32,000
  characters shown 100,000 times, or a 4 MB string a form draws 100 times each went past 6 GB, from
  files of 1 to 67 KB. Shown text now costs an operation for every 16 bytes its strings hold, decode
  to past that, and carry as their runs' font names, a space a `TJ` writes counting a byte, and one
  more for each byte of a string set a glyph a run, charged as it is shown. A page its text takes
  past 1,048,576 is refused as `resource_limit`, exit 2, and the refusal now ends
  `, or shown text bytes / 16`. And what a document's pages keep until its artifact is built may be
  65,536 runs and 4 for each byte of the file, 64 bytes of codes, text and font names counting as a
  run: pages sharing one stream keep text a file's size does not bound, and 32 of them sharing a
  stream of 250,000 one-letter strings, 7.6 KB, are refused in 290 MB where they went past 6 GB.
  Each of 34 such shapes is refused by name in at most about 620 MB. Of 6,222 PDFs of the corpora
  and fixtures here, the most text one page shows costs 13,101 operations, and the densest document
  keeps a quarter of what its file allows. What it gives up: a 4.7 KB file showing one 4 MB string,
  read in 200 MB, is refused; what a file may keep grows with its size, so what one of 250 KB keeps
  may still take 1.3 to 1.6 GB; a page copied onto pages that share its stream is refused past a
  number of copies, 13 of a dense table keeping 49,437 runs; and `tag` refuses a document whose
  rewritten pages, deflated, leave a file too small for its text, as `extract` would refuse that
  file. `extract` and Markdown are byte-identical, old build against new, on 7,657 PDFs, and
  `overlay` on 312 of them. Instructions on 14 large files move by -0.4% to -0.1% and peak memory by
  noise; one chart page, which its text pushes into the pass that reads pages alone, takes 24% more,
  about 0.1 s.
- **A stream cut short by its failed check is counted once** (decision #183).
  `content-stream-check-failed-short` counted a stream, and added the bytes it lost, at every
  reading of it, not once: drawn by two pages it was two streams, and on a page dense enough to be
  read again alone, which #210 sends more pages to, it counted twice. One such page of 1.2 KB
  declared 2 streams and 551,424 bytes lost; it now declares its 1 stream and 275,712 bytes. No
  output of 13,878 PDFs moves.
- **Four shapes of page are read in one pass, where each took time in the square of its size**,
  so a page of a few KB ran for minutes. A form drawn under many saved states copied the page's
  state stacks at each `Do`: 100,000 of each, in 2 KB, ran past two minutes, and takes 0.2 s. Each
  run read every open marked-content sequence: 150,000 `BMC`s and as many runs took 28 s, and take
  0.5 s. Each `TJ` gap counted its run's characters again: one string and a million numbers took
  34 s, and take 0.6 s. And an operation spanning many `/Contents` streams was walked again for
  each stream ending inside it: 1,000 streams took 54 s, and take 0.5 s. Peak memory does not
  rise, and no output moves: `extract`, Markdown and `overlay` are byte-identical, old build
  against new, on 13,878 PDFs, and instructions on the largest files are level or lower.
- **Figure regions are found in time `n log n`, where they took time in the square of the page's
  paths**: clustering compared each path with every other in reach of it, and each path and each
  cluster read every run of text on the page. One 1-point box painted 150,000 times took 31 s, and
  takes 0.3 s; with 150,000 runs on the page, 58 s, and 0.6 s; 150,000 outlined boxes 400 points
  square, each overlapping tens of thousands and none inside another, 16 s, and 0.5 s; and 500,000
  boxes, which the page ceiling still admits, ran past two minutes, and take 0.8 s in 1 GB.
  Decision #46's rule is unchanged and no output moves: `extract`, Markdown and `overlay` are
  byte-identical, old build against new, on 13,878 PDFs, and on the largest files instructions are
  level and peak memory at most 1.5% higher.
- **Three more checks stop reading every earlier paint, line or run for each one**, where each took
  time in the square of the page's paths: a fill read back through every earlier fill for the last
  that contains it (`ruled-rects-v12`); a run of text read every paint too wide for the backdrop's
  grid, and every paint listed in a crowded cell, for the last one touching it (decision #139); and
  a line that might strike or underline a run (decision #154) read every vertical line for one at
  its ends, and every run within the page's biggest em of it. The first two now ask an index of the
  boxes before them, which reads the last few hundred one by one and builds itself only past them;
  the third sweeps down the page. 150,000 overlapping boxes 400 points square took 7.7 s, and take
  0.5 s; 100,000 nested frames of three lines with 100,000 runs, filled, ran past two minutes, and
  take 2.4 s, and stroked, 99 s, and 2.6 s, or 8.4 s, and 1.4 s, with the runs invisible; and 40,000
  underlined words beside one 500-point letter, 3.3 s, and 1.9 s. No rule changes and no output
  moves: `extract`, Markdown and `overlay` are byte-identical, old build against new, on 13,878
  PDFs, and on the largest files instructions are at most 0.3% higher and peak memory within 1.1%.
- **A page of many short rules is read in step with their number** (review), where it took time in the
  square of it. Joining a line stroked segment by segment (decision #89), each stroke read every
  line joined so far for the first it carries on; and each rule read every bar a thick stroke draws
  for the first it lies in, whose height says whether it can underline (decision #105). The lines
  are now held by where they end, and the bars in the index of boxes the checks above ask. 3,000
  lines of text among 60,000 rules, in 347 KB, took 3.8 s, and take 0.55 s. No rule changes and no
  output moves: old build against new, `extract` is byte-identical on 13,878 PDFs, and Markdown and
  `overlay` on 1,200 of them. On 40 real chart pages and the largest files instructions are level.
- **A chart's line is compared with the lines near it, not with every line read before it** (review).
  The line-chart rule (decision #66) leaves out a line drawn over a series it has read, and drops a
  shorter series that lies wholly on a longer line; for both, every point of a line was compared
  with every point of every series. The series are now held by the cells their points stand in, and
  two lines are compared in one walk along both. A page of 13,333 lines of three points, each apart
  from the others, in 107 KB, took 1.27 s, and takes 0.11 s; four lines of 100,000 points each took
  49 s, and take 0.28 s. No rule changes and no output moves: old build against new, `extract` is
  byte-identical on 13,878 PDFs, and Markdown and `overlay` on 1,200 of them. On 100 real files that
  draw such lines instructions are level at the median, and 39% lower on the page of most points.
- **The bar-chart rule stops reading every label for each bar, group and legend entry**, where it
  took time in the square of the page's labels and bars (decision #42): each segment read every
  label for a number set on it, and a single bar every label for one past its end; each group read
  every label for the categories at its base, and each category every bar for one it is set on
  (decision #86); and each legend swatch read every label for a name beside it, for the lines that
  name wraps onto and for text between it and its chart, and every bar and dot for the next entry
  its name runs into (decision #88). Each now asks an index of boxes round the page's labels, and
  of its bars, built once a page. 40 rows of 290 bars, each with its number and its category, took
  75 s, and take 1.0 s; 10,000 legend entries over one chart, 20 s, and 1.3 s; and 200,000 boxes
  among 100,000 words, 21.6 s, and 2.8 s, or 11.8 s, and 3.7 s, set in stripes. On real chart pages
  instructions fall 12% to 38%. No rule changes and no output moves: `extract`, Markdown and
  `overlay` are byte-identical, old build against new, on 13,878 PDFs, and on the largest files
  instructions are within 0.7% and peak memory within 1.7%.
- **The bar-chart rule stops comparing a chart's bars, colours, cells and charts pair by pair**,
  where it took time in the square of a page's bars or charts (decision #42): each bar read every
  bar of its colour for one drawn twice over it, and every column for the one it starts; each run
  read every colour seen for each bar, and sorted its colours for every period it tried; each
  series read every bar of its chart, and each group every cell; each bar's number was weighed
  against every other's, and each category against every other for the one at a height; each
  series read every swatch on the page, and each swatch every bar and chart of its colour; and
  each panel of small multiples read every chart for the next one right of it, every label and
  panel for its title, and every title in its row (decision #91). Each now looks its answer up,
  and a table holds only the cells it prints, where it held one for every group and series. 5,000
  charts of three bars took 42 s, and take 0.8 s; one chart of 20,000 bars, 6.6 s, and 0.9 s; a
  row of 3,000 small multiples, 55 s, and 0.3 s; and 10,000 stacks of two segments, each its own
  colour, or 100 rows of 100 small multiples, ran past 200 s, and take 1.0 s. Three stress pages
  of many paths and labels are up to 0.06 s (3%) slower. No rule changes and no output moves:
  `extract`, Markdown and `overlay` are byte-identical, old build against new, on 13,878 PDFs. On
  real chart pages and the largest files instructions are within 0.5%, and peak memory within 1.2
  MB on chart pages and 1.2% on the largest files.
- **A legend's names are read once a line**, where they took time in the cube of a column of names
  (decision #88): each swatch near a chart read its name's lines again, each line read every bar on
  the page for one just left of it and every line read before it, and each name weighed against
  another was joined in full, as was each name a series coloured by category asks (decision #107).
  Each line's next is now read once, a bar just left of it looked up by its end, names compared by
  their text read backward in a trie, and a label found among a name's lines by the line both
  names end at, or, where two lines read on to one, by jumps of 2^j lines.
  2,000 names in one column beside a chart, among 10,000 other bars, took 45 s, and take 0.10 s;
  8,000 among 40,000 bars take 0.35 s. No rule changes and no output moves: old build against new,
  `extract` is byte-identical on 13,878 PDFs, and Markdown and `overlay` on 1,200 of them. On the
  largest file and 10,000 legend entries over one chart instructions are within 0.2%, and peak
  memory within 3 MB.
- **A column of legend names over its chart is read once**, where it took time in the square of
  its names: each swatch read every line under it for a label standing between it and the chart's
  bars, and each line was its own name's. The swatches are now asked from the bars up, each lent
  what was read under those below: the last label found standing, asked first, and, where a
  swatch below was clear over a line of its name and its name's first line is a line of this
  one, only the labels down to its foot, and those it found level with it. 8,000 names in one
  column over a chart took 3.2 s, and take 0.15 s. No rule changes and no output moves: old
  build against new, `extract` is byte-identical on 13,878 PDFs, and Markdown and `overlay` on
  1,200 of them. On the largest file, 10,000 legend entries over one chart and 8,000 names beside
  one, instructions are within noise and peak memory within 3 MB. No more labels are kept level
  with swatches than the page has, where names in a row reading on to one line, with labels
  level with every swatch, kept the two's product (review).
- **A legend's names at many left edges are read as one column** (review). A name's lines are those
  at its own left edge, give or take half a line's height, and the whole column was read, and what
  was read kept, again for each left edge, so time and memory grew with the names times their edges.
  What is read on from a line is now kept with every left edge it holds under: as far as the next
  line's own reach, and up to the first edge under which another line stands there. So is what a
  swatch is lent. No more is kept than a fixed number for each label, and of the names' text for
  each of its characters, and what is dropped is read again. 4,000 names over a chart, each at its
  own left edge, took 9.7 s and 2.7 GB, and take 0.11 s and 43 MB, as at one edge. No rule changes
  and no output moves: old build against new, `extract` is byte-identical on 13,878 PDFs, and
  Markdown and `overlay` on 1,200 of them. On 40 real chart pages and the largest files instructions
  are level, and 8,000 names at one edge over a chart take 11% more of them in the same time.
- **A space a page draws on its own is given to its chart label from the label's line** (review).
  Each such space read every label on the page for the one it stands in, so time grew with the
  spaces times the labels. Each line of labels now finds the spaces at its own height, and each
  space its label by its left edge. 40,000 labels and 40,000 spaces under a chart took 2.4 s, and
  take 0.54 s. No rule changes and no output moves: old build against new, `extract` is
  byte-identical on 13,878 PDFs, and Markdown and `overlay` on 1,200 of them. On 40 real chart
  pages and the largest files instructions are level.
- **A table's rows are read once, not again by every rule that asks about them** (review).
  Every clause of the whitespace table rule set the cells' text down anew, and one sorted the rows'
  runs once for each column. A cell now keeps what it says, and one reading of the rows finds every
  column they divide at. 4,000 rows of two words took 7.6 s and take 0.47 s; 200 rows of 128 columns
  took 4.1 s and take 0.21 s. No rule changes and no output moves: old build against new, `extract`
  is byte-identical on 13,878 PDFs, and Markdown and `overlay` on 1,200 of them. On 40 real chart
  pages and the largest files instructions are level.
- **What looking for tables on one page may cost is bounded** (#214). The whitespace table rule tries
  a table at every line it has placed in none, and reads each side of two tables set side by side to
  the end of the page, so a small page could state lines that are read again and again: one of 13 KB
  took 9.4 s and takes 0.4 s, and one of four times its rows 0.5 s. What the tries read is now
  counted, and past 4,194,304 cells and 64 for each run the page holds the rule stops. The tables it
  has found stand, and `tracks-table-candidate-refused` says the page had `more tries than the page
  is given`. Of 13,990 PDFs the page that needs most needs 283,006, and no output of the 13,878
  compared moves.
- **What comparing the lines on one page may cost is bounded** (#215). The line-chart rule compares
  a line with the lines near it, and a page may draw lines that are all near each other and no two
  the same: 10,000 lines of 20 points, each point at one of three heights, 101 KB, took 2.6 s and
  take 0.16 s, and 48,000 of them 34 s, and 0.5 s. What the comparisons read is now counted, and at
  4,194,304 the rule stops and reads no table on that page, and a new limitation,
  `line-chart-rule-stopped`, names the page. Its text is still read, and the other table rules still
  run; the pie rule, which runs next, may read a number there that a line chart would have held. Of
  13,878 PDFs the page that needs most needs 2,467, and no output of them moves.
- Over 1,000 PDFs of a public web crawl #207 reads 8 that were refused and changes no other file's
  `extract`, Markdown or `overlay`, and `extract` of 6,545 benchmark PDFs is byte-identical. #209
  and #210 change no output of 15,090 local PDFs. No rule id, shape or profile field moves.
- **A saved artifact is read back in about a quarter less time, and a PDF costs 3 to 9% fewer
  instructions.** Every command that takes an `extract` artifact checks its fingerprint first, and
  did so on one thread; it now uses them all. `markdown` on `nist-sp-800-37r2`'s artifact goes from
  1.83 s to 1.41 s at two threads and 1.27 s at twelve, **for 30 MiB more peak memory at twelve**
  (653 to 683 MiB) and 7 MiB more at two. Reading a PDF decodes each embedded font program once,
  where it was decoded up to three times; proves node ids distinct by their order, where it kept a
  set of them; and `extract` leaves its record for the exit to free. `nist-sp-800-53r5` peaks 38 to
  47 MiB lower in `extract`. No output moves: `extract`, `classify` and the projections are
  byte-identical, old build against new, on 1,222 documents, and `overlay` and `tag` on 476.
  `docs/measurements/memory-ceiling/` §23.
- **A release's engine is built by profile, and reads a large PDF in 9 to 15% less time on Linux, 10
  to 13% on Windows and 16 to 18% on Apple silicon**, at one to four threads. At twelve, on Apple
  silicon, it is 1 to 9%, where the clock is unsteady. On an Intel Mac the fastest times are lower
  too, on machines too unsteady to say by how much. `ci/release-artifacts.sh` builds the engine
  instrumented, runs it over the gate corpus and the small fixtures, and builds it again from the
  counts; the packaged engine must write what the instrumented one did. Over PDFs it was not trained
  on, `extract` costs 9 to 16% fewer instructions, and over large office files 6% fewer, both read
  on Apple silicon only. No output moves: byte-identical to the plain build on 1,222 documents. Two
  builds of one commit no longer give one binary, and a build from source with
  `cargo build --release` has no profile. `docs/measurements/memory-ceiling/` §24.
- **A large PDF reads in 14 to 27% less time again**: 27% at one thread, 19% at four and 14% at
  twelve, on the 492 pages of `nist-sp-800-53r5` in an engine built by profile on Apple silicon. A
  text node's fields were declared out of the order its keys are written in, so every node's keys
  were sorted and its bytes moved; they are now declared in that order, and a test holds them to it.
  Small files gain less, about 5% of their instructions. `markdown --source` takes 11% less at one
  thread and the same at twelve. No output moves: `extract` is byte-identical, old build against
  new, on 415 PDFs. A program that serializes `Node`, `TextRunAttributes`, `PdfLocator` or
  `PdfTaggedLocator` other than through c14n sees their keys in the new order.
  `docs/measurements/memory-ceiling/` §25.
- **A PDF that is mostly one large drawing reads in 22 to 33% less time.** A page's content stream
  is inflated once where that inflate fits a cap; past it that try is thrown away and the stream is
  inflated twice more. The cap was 256 KiB and is now eight times the stream's own bytes, up to 16
  MiB. The output does not move, and a file without such a stream costs what it did: 59 of 1,218
  PDFs hold one. What it gives up: a file made to inflate past the page's 64 MiB ceiling, or whose
  stream is cut short, is refused as before, and can hold 16 MiB for each page read at once while it
  is: on macOS, 204 MiB at twelve threads where it was 14.
  `docs/measurements/memory-ceiling/` §26.

### Text no reader of the page can see is left out (decisions #203 and #204)

**A document may draw text where its page cannot show it** — a page cut from a wider original is the
case in practice — and the projections wrote it as though a reader had seen it. They no longer do.

**The rule keys on geometry alone.** A run whose box the page does not hold at all is left out;
a run whose box the edge merely cuts is kept, because part of it is on the page. The earlier
form of this rule also required the run's `off-page-text` finding, which tests the run's *origin* —
so a run starting off an edge and running back onto the page was dropped with the rest, and a run
whose origin sat on the page kept text nobody could see.

**Measured on four corpora.** opendataloader-bench: overall 0.839276 → 0.847360, NID 0.898684 →
0.906580, MHS 0.725806 → 0.735727, TEDS unchanged, 0 of 200 documents down. ParseBench's
`text_content` and ParseBench-2's text dimension both move the same way, and ParseBench-2's text
dimension had to be scored with `--next` to move at all — through the per-group pipeline it reported
`"total_examples": 0` in every arm without erroring. On the owner's private corpus the rule fires on
2 documents of 124 with no new refusal, crash or timeout in any arm.

## [0.67.0] — a page says what it lost, more damaged documents are read, and a page reads from its pixels

**A MINOR, because readers, both projections and five shapes changed.** 61 commits since the
`v0.66.0` tag `1c9c0b1`, four of them merges, decisions #177 to #202. What it adds, by entry below:

- **A page says what it lost, and the loss travels.** A page that could not map its text to
  characters now carries the count scoped to itself — runs lost and runs kept, two integers and no
  ratio (#201) — and the Markdown, HTML and elements artifacts carry those per-page entries as
  **`source_losses`** (#189), so a reader of the Markdown learns what the stderr line used to say
  alone. A scanned page no recognizer read and a page whose form XObjects were not entered are
  named there too (#193). A page that kept *no* run is `unsupported` and its document `partial`
  (#190), and `classify` names such a page with its counts and an OCR-need reason (#191). Runs
  holding a control or private-use character are counted (#192).
- **More damaged documents are read instead of refused.** A page this reader cannot read now fails
  alone and the document's other pages are read (#197); a comment followed by more white space than
  its line end is white space, not a tokeniser error (#194); a structure-tree reference to an object
  the file does not hold is null and counted (#195); bytes appended past `%%EOF` no longer hide a
  document (#177); and a content stream that decodes in part is refused under all three filters
  rather than one (#180), while one cut short by a failed check declares the bytes that did not come
  back (#183).
- **More fonts and scans are read.** A composite font under one of the eighteen `Uni*-UCS2` or
  `Uni*-UTF16` CMaps is read without a vendored CMap file (#196), and `--ocr` reads a scan stored as
  a CCITT Group 3 or Group 4 fax image (#178).
- **A page can be read from its pixels, opt in.** `extract --ocr-undecoded` renders a page that lost
  text to its fonts and recognizes it, in place of its extracted runs (#199) — built only after
  pixel identity was proved across five platforms, and preceded by the stderr line naming the two
  commands that did the same by hand (#198). The npm and Python packages ship neither binary it
  needs.
- **Lists, headings and marks.** A tagged list item is read through a `/NonStruct`, `/Span` or `/P`
  wrapper (#184) and through a `/Link` (#202); a heading candidate is the runs reading order puts on
  one baseline, not those sharing a `y` across the page (#187); and a raised or lowered mark holds
  its line inside a tagged element (#185), on an untagged page (#186) and inside an inferred heading
  (#200).
- **Declarations and the SDKs.** A Markdown or HTML projection names the profile that actually read
  the document (#179), the whitespace-tracks rule names the clause it refused a candidate on (#182),
  and the Node SDK's stdout ceiling is Node's own string limit rather than a number of its own
  (#188).

`markdown_rule` and `html_rule` reach `markdown-blocks-v19` and `html-blocks-v19`,
`cmap_data_version` `annex-d-encodings-6`, `heading_inference_rule` `type-size-v9`.
`profile_sha256` is `sha256:01c5899a…`. **Five shapes move**: representation 0.8.0 → 0.9.0, Markdown
1.1.0 → 1.2.0, HTML 1.0.0 → 1.1.0, elements 0.1.0 → 0.2.0, and classification 0.1.0 → 0.2.0 — a
record or artifact at the older version is **refused**, because its silence is not a zero.
`OmissionReason::ReplacedByRecognizedPage` is new, which breaks a Rust caller that matches that enum
exhaustively. Nothing is on crates.io, npm or PyPI.

### A tagged list item is read through a `/Link` too (decision #202)

**Decision #184 let `list_role` walk outward past a wrapper that states no structure of its own**
— `/NonStruct`, `/Span`, `/P` — and stop at anything else, because a table cell or a figure inside
a list item is not the item. `/Link` stopped the walk, and a hyperlinked list item is still the
item: its text is the item's, not a structure beside it.

**The effect was not a missing bullet. It was a shredded item.** A reference list whose author
names each sit in their own `/Link` came out as eight blocks for one reference — the number a
bullet, the first name a paragraph, the punctuation a bullet, and so on. A list of links put each
item's label in a bullet, ejected its URL into a paragraph, and made the trailing description a
second bullet. Both read as one item now.

**A census chose the role, and refused the one the open question named.** `OPEN-WORK.md` called
`/Div` the obvious absentee and asked for a count first. Over 4,970 distinct public documents —
keyed by sha256, so the 1,542 paths ParseBench v1 and ParseBench-2 share count once — the role
that stops the walk is `/Link` on 969 runs in 9 documents, `/L` on 265 in 4, `/Sect` on 26 in 1,
and **`/Div` on none**. That is 1,260 runs missed against 59,407 resolved, and no document loses
its list entirely. `/L` and `/Sect` stay refused on what they declare: an inner `/L` is a sub-list
whose own items are the items, and `/Sect` states structure of its own.

**What moves.** 8 of 5,086 distinct public documents, markdown and html the same 8.
opendataloader-bench 0 of 200, office-resumes 0 of 20, financial-en 0 of 12, DocuShell's résumés
and fixtures 0 of 84; the private set 4 of 128, all of them repairs with no document text lost.
Every refusal is identical on both sides. ParseBench-2 rises in both lanes and nothing falls —
formatting 0.7146226 → 0.7147468, text 0.5786410 → 0.5787394, overall 0.5473718 → 0.5474089.
ParseBench v1's chart, layout and table are bit-identical over 194 metrics; `text_content` falls
on 7 metrics (worst −0.0003922) and `text_formatting` on 4 (worst −0.0021552), which is **one rule
on one document**: `text_simple__recommend`'s `is_underline`, where both sides write the underline
and the matcher joins across a paragraph break but not across the two list items the candidate
writes. The document declares all three runs under `LI/LBody`, so one item is the truth and this
change fragments nothing new — it moves already-split runs into the list. Joining them wants a list
item keyed by its `/LI` ancestor, which is its own decision.

`markdown_rule` and `html_rule` reach `markdown-blocks-v19` and `html-blocks-v19`, and
`profile_sha256` becomes `sha256:1d651d58…`. No other rule id moves. Determinism: 200 documents,
two runs, 199 byte-identical over the whole envelope. Peak RSS −1.4% on minima, wall +0.4%.

### A page that lost text to its fonts says so, with the runs it lost and the runs it kept (decision #201)

**`broken-font-encoding` counted the runs this profile could not map once, for the document, naming
no page.** A page that kept 2 of its 317 runs therefore stayed `processed`, and
`Assurance::page_binding_status` answered `Ok` for it. Each such page now also carries the code
scoped to itself — `N text run(s) lost, M kept`, two integers and no ratio — beside the document
total, which is unchanged. `page_binding_status` answers `CapabilityLimited` for it. `M` counts
drawn runs, not recognized ones.

The stderr line of `extract`, `markdown`, `html` and `elements` names the first ten such pages with
both counts and the number of the rest. Limitation bytes are added to documents that lost a run and
to those only; no rule id, schema version or profile field moves, because a limitation is none of
them.

**Numbered #188 on its branch** (`feat/rag-trust`, PR 83) and in its commits, and renumbered when
main's own #188 — the Node SDK's stdout ceiling — took that number first.

### A raised or lowered mark holds its line inside an inferred heading too (decision #200)

**`mark_pair_shares_a_unit` filtered out any run carrying `inferred_heading`**, on decision #131's
clause that a mark set beside a heading shares the heading's unit and is no line of it — a clause
decision #186 looked at, kept deliberately, and dropped the **bold** one beside. **The effect was
never a mark held off a heading: the heading was cut in two.** A heading carrying a footnote caller
after its first word — `Results`, a raised `1`, ` and Discussion` — came out as `# Results` over
`# and Discussion`, and the lone caller could rank as a heading of its own, a one-character digit
line reading at any size under `type-size-v9`. The ground truth joins the caller to the heading's own
text, so the exclusion was wrong about the documents and not only about the shape.

**This is not a regression.** Binaries built before decision #187, at #187, and from a rejected
grouping candidate all write those two headings. The narrow case — a heading whose first large letter
is followed by a mark — came from CodeRabbit's review of PR 80; the general case is wider.

**A grouping repair was built, measured and refused beside it.** `page_heading_lines` keys a
candidate line by adjacency in reading order, so a mark splits the candidate line three ways where
the older map had grouped the runs either side of it. Holding the open line per stream repairs that
asymmetry — and produced **byte-identical Markdown on all 200 opendataloader-bench documents**.
Candidacy is not what splits the output, so the change bought nothing and would have moved
`profile_sha256`, which drags the npm pin. It is out of this commit.

**Measured** in
[`docs/measurements/raised-marks/200-2026-12-04.md`](docs/measurements/raised-marks/200-2026-12-04.md).
opendataloader-bench: overall 0.839213 → 0.839276, MHS 0.725587 → 0.725806, NID 0.898677 →
0.898684, TEDS identical, 7 document-metrics up and 1 down with none from a perfect 1.0000 and every
mover read against its ground truth. ParseBench v1 and ParseBench-2, both lanes each, every side
running its own inference: chart up on both benches, **nothing falls on ParseBench-2 at all**, and
ParseBench v1's layout, table and text_formatting are bit-identical. The private corpus changes
**0 of 250** outputs with no new refusal, crash or timeout; the made-up resume and financial sets
move none of 1,074 and 992 scored fields; DocuShell's 214 made-up documents move 4, all of them this
repair removing an orphan caller block. Determinism: 214 documents, two runs byte-identical over the
whole artifact envelope. Peak RSS is flat; the time bars are bounded rather than resolved, because
another worktree compiled throughout and the run-to-run spread exceeded the 5% bar.

**Two ParseBench text_content examples dip, and the owner accepted both on 2026-12-04.** On both,
the benchmark's own expected Markdown holds the line whole exactly as the candidate now does — an
ordinal suffix and an affiliation marker, each torn in two before this change. Resolved to exact
fractions, 35/38 → 34/37 and 106/110 → 105/109: the count of sentences the benchmark did not expect
is **unchanged**, and only the denominator falls, by the one boundary the repair removed. Aggregate
effect −0.0000003. Accepted on decision #184's grounds — the engine is right about the document
and the metric is measuring its own denominator.

**What does not move.** `heading_inference_rule` stays `type-size-v9` — heading candidacy is
untouched — and `elements_rule` does not move. `body_line_continues` is untouched, so a bold line
still keeps its own block and decision #186's regression case still passes. A mark still cannot join
two *different* lines. `inferred_heading` is set in exactly one production place in the workspace, in
the PDF crate, so the clause this decision removes could only ever have fired on a PDF whose own
structure the engine had to infer. `markdown-blocks-v18` and `html-blocks-v18` move together, because both
projections call one `script_continues`.

### A page that lost text to its fonts may be read whole from its pixels, opt in (decision #199)

**`--ocr` reads only a page with no drawn text** (`docs/07-VERIFY-BOUNDARY.md` §7), so a
`broken-font-encoding` page never reached the recognizer. `extract --ocr-undecoded`, and `markdown`
with `--source` and the flag, now run `ethos-parser-assist render --without-images` on each page
counted under that code and send the PNG to `ethos-parser-ocr` as a `rendered` image, with the
orientation model skipped. **Without the flag no byte moves.**

**Built in stages, pixel identity first.** A page must render the same bytes everywhere, and hayro's
`vello_cpu` picks NEON, AVX2, SSE4.2 or no SIMD at run time. `assist/tests/data/renders.txt` pins
the PNG digests of 105 fixture pages and CI renders them on Linux x86-64 and arm64, Windows x86-64
and macOS on both. **With images drawn, three pages moved on x86-64** and one of them again on
Windows — hayro's image decoders and resampler pick SIMD paths by CPU too. **Without images, all 105
matched on all five.** So `--without-images` leaves every image out and refuses a page whose Type3
glyphs draw images, those glyphs being text it would otherwise drop; 2 of the 277 affected files
have such a page.

A page read this way holds its recognized runs first and its extracted runs after them, in no line,
block or table, and `broken-font-page-recognized` names it with both counts. Markdown and HTML leave
the kept runs out under `replaced-by-recognized-page-v1`. A page not read keeps its runs and is
named `broken-font-page-not-recognized` with the reason — `type3-glyph-images`, `render-failed`,
`render-not-png`, `image-size-mismatch`, `nothing-recognized`, or the recognizer's own refusal.

**The census that justified it:** 277 of 6,210 distinct benchmark and fixture PDFs have such a page,
and on 9 of 40 read from their pixels the runs that did decode are **not the page's text** — pdfium
reads the same. **The npm and Python packages ship neither `ethos-parser-assist` nor
`ethos-parser-ocr`**, so the flag is unavailable there.

### A page that lost text to its fonts names the two commands that read it from its pixels (decision #198)

**The page was named but no way to read it was.** The stderr line that `extract`, `markdown`, `html`
and `elements` print for `broken-font-encoding` now ends with
`ethos-parser-assist render PDF PAGE page.png` and `ethos-parser markdown --source page.png --ocr`.
Nothing on stdout, in the record or in any artifact moves.

**Measured before it was written**, on 210 pages whose text is known
(`docs/measurements/rendered-ocr/`): words F1 .98, and 4 to 7 numbers in 1,000 misread on financial
tables, 1 to 2 on simpler tables, 14 to 25 on dense ones; `₹` never read, with four amounts gaining
a leading 7; small print missed, 37 to 69% of the words on eight dense pages; and one upright page
in 210 turned upside down by the orientation model and read as junk.

### A page this reader cannot read fails alone, and the document's other pages are read (decision #197)

**A page's own error refused the whole document** — a content stream it could not tokenise, a font
it would not decode, a malformed page — and every page that read with it, though contract §7 makes
partial processing a first-class outcome. Such a page is now `unsupported` or `failed` in
`page_states`, as its error was, under `page-not-read`: page-scoped and conditional, its `lost` 1,
so every projection's `source_losses` names it and all four commands name it on stderr. The run is
`partial`, and a failed page has no page record.

**What still refuses the document:** a budget, encryption or I/O error, and a document none of whose
pages read, which fails with its first page's error as before. `tag` still refuses a document with a
page not processed.

Of 8,777 benchmark and fixture PDFs **no record moves**: the 4 refused for a `GBK-EUC-H` font are
single pages and still refused, and the one multi-page document refused for a page fails on every
page. A three-page fixture holds the behaviour instead.

### A font under a `Uni*-UCS2` or `Uni*-UTF16` CMap is read (decision #196)

**A composite font naming one of Adobe's predefined CMaps, with no `/ToUnicode`, refused the
document**, because those CMap files are not vendored. Eighteen of them — the `Uni*-UCS2` and
`Uni*-UTF16` CMaps of PDF 32000-1 Table 118 — need no file for the text: each code is its
character's own UCS-2 or UTF-16BE value. Those codes are now read as such, a surrogate pair as one
four-byte code and a `-V` form as its `-H`. A surrogate standing alone is no character; its run is
omitted and counted under `broken-font-encoding`.

**The widths stay absent**, because the CIDs `/W` is keyed by need the CMap file, so these runs carry
no advance and no box, as under `/Identity-V` (decision #80). Every other predefined CMap stays
refused.

Of 8,543 benchmark PDFs, **17 refused before are read**, their text holding 611 of the 747 words
LiteParse and pdfium agree on — 609 of 612 in sixteen of them, the three missing being Chinese
phrases those two divide and this engine does not. `cmap_data_version` moves to
`annex-d-encodings-6`, so **`profile_sha256` moves in every artifact**; no schema version or rule id
moves.

### A structure-tree reference to an object the file does not hold is null, and counted (decision #195)

**An element whose cross-reference row lists offset 0, or no row in use at all, refused the whole
document**, while `/Contents` already read such an object as the null PDF 32000-1 §7.3.10 makes it;
qpdf calls offset 0 a common error. The `/K` walk now reads it the same way, and
`structure-reference-undefined` counts the references. The runs the missing element would have
claimed are counted under `structure-mcid-unbound`, as any unclaimed run is. A reference the table
lists *in use* that does not load still refuses the document.

Of 8,543 benchmark PDFs, **two documents refused before are read**: one with three such references,
holding 189 of the 191 words LiteParse and pdfium agree on, and one with a single reference holding
all 446, whose 2,373 runs are then unclaimed and declared so.

### A comment followed by more white space than its line end is white space (decision #194)

**`lopdf` 0.44.0 reads one line end after a `%` comment and then requires a token.** A comment
followed by a second line end, or by an indented line, stopped its content decoder and the document
was refused rather than read in part. PDF 32000-1 §7.2.4 reads a comment as white space. Where a
page's content does not tokenise, each comment that stops an operation's start that way is filled
with spaces and the page is tokenised again. The tokeniser's own walk finds them, so a `%` inside a
string or in image data is never taken for one, **no byte offset moves**, and a page that tokenised
before pays nothing.

A comment *between* an operation's operands still refuses the page, and `tag` still refuses such a
page, since it writes the page's own bytes back. Of 8,543 benchmark PDFs **one file is read that was
refused**, all 155 words LiteParse and pdfium agree on included.

### A scanned page and a form not entered are named in every projection (decision #193)

**`source_losses` held only `broken-font-encoding`.** A page showing images no recognizer read
(`scanned-page-not-recognized`) and a page whose form XObjects were not entered
(`form-xobjects-not-descended`) were named in the record alone, so a reader of the Markdown could
not learn that the page's text was missing. Each page entry of those two codes now holds `lost` —
the images the page draws, inline ones included, and the XObjects not entered — so each reaches
`source_losses` in every projection. **No `kept`:** neither code counts what was read.

`xobject-name-unresolved` is deliberately not moved: most of its causes draw nothing in a viewer
either, so a page entry would overstate the loss. Losses scoped to the document rather than a page
stay in the record, because `source_losses` is per page.

Of 7,534 benchmark PDFs, **613 gain one scanned entry each**, with `lost` from 1 to 3,328 — the
largest a page setting its text as 3,328 images. No benchmark PDF has a form not entered.

### A run holding a control or private-use character is counted (decision #192)

**A font's character map can be wrong, and the record said so only for `U+FFFD`:** a run holding
`U+0003` or `U+E000` read as ordinary text. Runs holding a control character that is not white space
are now counted as `control-character-in-text`, and runs holding a private-use one as
`private-use-character-in-text`. The characters are kept as read.

**A count, not a verdict:** a symbol font's bullets are private-use characters too, and the count
does not tell those from a broken map. Of 7,470 benchmark PDFs, **24 hold a counted control
character** (509 runs) and **417 a private-use one** (34,037 runs); tabs, in 95 files, are not
counted.

### `classify` names a page that loses text to its fonts (decision #191)

**`classify` interpreted no text**, so a file whose page kept 2 of its 317 runs got exit 0 or 1 with
no reason saying so, and a router had nothing to send to OCR. A sampled page's text is now
interpreted by `extract`'s own interpreter — to count the runs it loses and keeps, and for nothing
else: `text_runs_lost` and `text_runs_kept` on its row, and the OCR-need reason
`broken-font-encoding` where any run is lost. **No threshold.** A page whose text the interpreter
refuses has null counts, never zero. `garbled` — text mapped to the wrong characters — is still not
detected and still declared, and the sample stays eight pages, so a loss past it is not seen and
`classify-sample-bound` says so.

Of 7,534 benchmark PDFs **all 329 that lose a run on a page `extract` reads are named**, 110 of them
moving from exit 0 to 1, and every count equals the record's on every page read. **Cost:** 4.9 to
8.3 ms on the median short PDF and 0.218 to 0.243 s on 733 pages — counting a change made with it, a
font's standard-14 metrics parsed only when a font names that face, which takes 2.5 ms off every
`markdown` and `extract` too. Classification schema 0.1.0 → 0.2.0; a 0.1.0 artifact is refused,
since its row's silence is not a zero.

### A page that kept no run of its text is `unsupported` (decision #190)

**A page drawing text of which nothing decoded was `processed` with an empty run list** — the state
of a blank page — so its document's terminal state was `complete`. Its state is now `unsupported`
with `broken-font-encoding`, its document `partial`, and its record stays in `pages`. A page that
kept *any* run stays `processed`: its two counts state the loss, and any threshold between them
would be this engine's judgement. A document that decoded nothing on any page is still refused
whole, and `tag` refuses such a document by its existing rule.

Of 7,653 benchmark files **329 lose a run and none holds such a page** — the one-page files that lost
every run being refused whole — so no measured byte moves.

### What a page lost travels with every projection (decision #189)

**Decision #201 counted a page's lost and kept runs in the record's prose, and no projection carried
it**, so a Markdown file read as whole wherever its stderr was not kept — as in both SDKs and MCP. A
limitation now holds the counts as `lost` and `kept`, written only where something was counted, and
the Markdown, HTML and elements artifacts carry the record's counted page entries as
**`source_losses`** — code, page, lost, kept — always written, so an empty list is a statement.

**Neither existing census fits:** `coverage` counts what the record holds and a projection dropped,
`structural_erasures` names no page, and `elements`' `omitted` lists nodes the record has. The MCP
`markdown` summary names each code's first ten pages, and the SDKs read the counts from the record
`extract` returns.

**Shapes move:** representation 0.8.0 → 0.9.0, since a 0.8.0 record of a page that lost text holds no
counts and would project as having lost nothing; Markdown 1.1.0 → 1.2.0, HTML 1.0.0 → 1.1.0,
elements 0.1.0 → 0.2.0. **A 0.8.0 record is refused and every `representation_sha256` moves**; no
rule id or profile field does, and no projected byte of text.

### The Node SDK's stdout ceiling is Node's own string limit (decision #188)

**`MAX_ARTIFACT_BYTES` was the literal `512 * 1024 * 1024` — 536,870,912 — which is 24 bytes above
the `buffer.constants.MAX_STRING_LENGTH` of 536,870,888 it existed to respect on a 64-bit build, and
twice the 268,435,440 of a 32-bit one.** A record landing in
that window passed `spawnSync`'s `maxBuffer` and then threw Node's `ERR_STRING_TOO_LONG` out of the
`.toString("utf8")`, instead of this package's named `ArtifactTooLarge`. The 24-byte window is
unreachable by chance; the override was not — `ETHOS_PARSER_MAX_BYTES` raises the ceiling and `0`
removed it, which is what a caller does when a document is genuinely large, and both widened the
broken range rather than closing it. `extract` on the 733-page `nist-sp-800-53Ar5` gate fixture
writes 1,127,317,160 bytes, so the size is not hypothetical.

The ceiling is now read from Node rather than written down, and an override is clamped to it, `0`
included, so `ArtifactTooLarge` is what a caller sees for any record too long to return. The error
names the limit instead of advising a raise that cannot help. **No Rust code, no artifact and no
`profile_sha256` is touched**, and the Python SDK has no equivalent limit. The limit is now declared
in `packages/node/README.md`, which it never was. `bounds.test.js` pins the ceiling to Node's
constant — reinstating the literal fails it — and the test that read `0` as "the old unbounded
behaviour" now says what `0` means for the byte ceiling, with its assertion unchanged.

### A heading-candidate line is the runs reading order puts on one baseline (decision #187)

**`page_heading_lines`' own documentation said a line is `markdown.rs`'s `LineKey`, and the code
keyed a `BTreeMap` instead**, so every run a page drew at one `origin_y` was one line however far
apart they stood. On a two-column page the reading-order cut found no `region` for — 17 of the 19
opendataloader-bench documents whose heading this engine writes as a bold line carry none — a
heading in one column was joined to the other column's prose. The joined line was not all bold and
ran to about twice a column's width, so neither the bold clause nor decision #47's label tier could
read it. `01030000000189`'s one heading, `4.3.2 Alignment Tuning`, was never a candidate, while
`01030000000188`'s siblings — the same style, on a page whose columns the cut did find — were. The
lines are now built by walking the runs in reading order, which also retires the sort the map's key
order needed.

**A one-character line is now read by its type, because the repair makes that necessary.** The size
clause keeps a line's *minimum* em so a drop cap beside body text cannot carry the line (§3.3), and
that works only while the body text shares the line. Once a line is no longer the whole baseline, a
drop cap at the head of a column is a line of its own and one letter would be the document's
level 1 — `01030000000079`'s `I` and `01030000000080`'s `T` each did become one, costing those
documents 0.685 → 0.457 and 0.561 → 0.331. So a line of one character is read as follows: a
**decimal digit** at any size, because a page sets a chapter's number in digits and
`01030000000021`'s ground truth opens `# 2` over `# The Lost Homeland`; a **letter** unless the line
is set at twice the body em or more, which is what a drop cap is — sunk into the lines it opens, so
its type spans two or more of them; and **no other character at any size**, because a mark standing
alone is a folio's rule, a bullet, an ampersand between two halves of a title or a dingbat, never a
section. The 2× bound is read off a drop cap's definition rather than fitted to documents, as
`HEADING_CUT_NUM`'s 1.2× is.

**A flat two-character floor was built first, measured, and refused.** It deleted five headings
whose ground truth names them — the section letters of two alphabetical indexes, ParseBench-2's
`text_misc__overlapping` (`# M`, `# O`, `# P`) and `text_multicolumns__3collist` (`# U`, `# V`) —
taking the first from 1.0000 to 0.5000 on heading formatting and the second from 1.0000 to 0.8000.
A single letter heading an index's section **is** a section of the document, so counting characters
was the wrong question; the floor's own comment asserted the opposite and was wrong. Separating the
two by type costs nothing elsewhere: opendataloader-bench is identical under both, and the private
corpus changes one document fewer. The bold clause's own two-character floor is untouched and has
stood since decision #38.

**The body em's line count stays keyed by the baseline, deliberately.** `EmTally` counts the lines
each size runs on and `BODY_MIN_LINES` is 10. Splitting a two-column baseline in two roughly doubles
every count, so a size that ran on fewer than ten lines reaches ten and becomes the body — on
`01030000000185`, a two-column paper, 11.96pt does exactly that, which lifts the cut above a 14.35pt
title and demotes it to a label. Ten was calibrated against the baseline count, and moving the
reference the ranks are read against is a decision of its own rather than a consequence of reading a
candidate line correctly.

**Measured, and the falls are shown rather than averaged away.** On opendataloader-bench's 200
documents: overall 0.837265 → **0.839213**, MHS 0.714550 → **0.725587**, NID 0.898662 → 0.898677,
TEDS identical. 189 goes 0.0000 → 0.9684 and 146 0.0000 → 0.2450; eight dimensions rise on five
documents and **one falls** — `01030000000007` MHS 0.512073 → 0.434772, where the engine now writes
`# Narratives in Chuj`, the ground truth's heading at the ground truth's level, in place of that
line at level 2 plus a spurious `# T`. The output moved towards the ground truth on both text and
level and the tree edit distance preferred two nodes with one of them wrong; the same document's NID
rises. That corpus puts two documents down even when handed its own exact 25 headings, so no heading
change on it can raise the mean and leave every document in place.

**ParseBench v1 and ParseBench-2 both rise overall and both lose individual pages**, which is
decision #184's shape exactly. On v1's 2,553 examples every dimension's rule pass rate is up or
unmoved — `chart` 0.17299 and `table`'s record match 0.52614 do not move at all, `layout`
0.76816 → 0.76851, `text_content` 0.65860 → 0.65861, `text_formatting` 0.45263 → **0.45312** — and
`text_formatting`'s composites rise with it: title accuracy 0.483799 → 0.484994, semantic
formatting 0.516439 → 0.516985, title hierarchy 0.456489 → 0.458144. **30 pages fall against 55
that rise**, worst `Official Statement_2025_0_p88` −0.1111 on layout. What dips is `text_content`'s
faithfulness (0.675069 → 0.675001), text correctness (0.708288 → 0.708110) and bag-of-digits
(0.736051 → 0.734785), and three of layout's detection metrics: splitting lines raises the
prediction count, so `precision_Text` goes 0.405302 → 0.403449 while `recall_Section` climbs
0.576363 → **0.592203**. The rises are the multi-column set by name —
`text_multicolumns__2colmercedes` +0.1333, `__4c` +0.0400, `__paper2` +0.0312 — which is the
population the repair is about. On ParseBench-2's 4,317 examples across 13 subsets the overall goes
0.547004 → **0.547083**, with `formatting` 0.713699 → 0.714186 and `forms` 0.684852 → 0.684943 up,
`layout` 0.617549 → 0.617441 down, and `text`, `tables` and `charts` unmoved; 55 examples lose a
metric against 72 that gain one, and 21 subset aggregates fall against 26 that rise. Worst
`fillable_forms/sfn01059__p1` 0.5714 → 0.0000 on `form_kv_md_id_f1_lenient`, then
`forms/filled__us--10_Schedule-C--p1__typed` −0.1818 on checkboxes and
`dense_tables/dense_table_205` −0.1500 on heading formatting.

**Each of the two ParseBench-2 documents that the refused floor took off a perfect score is back at
1.0000**, which is the check that found the floor wrong: a document already scoring 1.0000 is the
one case where "the metric preferred the wrong shape" cannot be the explanation, because the metric
and the document agreed completely before the change.

The private corpus changes 12 of 201 and **all 12 keep their own text byte for byte** — the anchor
map's `source` bytes and the emitted and dropped counters are identical on every one, so only
Markdown syntax moved. The made-up resume and financial sets move **0 of 1,743** numeric fields. The
integration track's 82 made-up resumes are byte-identical and 48 of its 49 test PDFs are; its 27
scored real resumes move 0 of 84 per-file cells, though three had an education block rewritten where
the keys score 0 either way — so that corpus cannot detect an education regression, and a resume
whose education reads correctly is untested anywhere. **Its corpora cannot reach the one-character
clause at all**: 103 runs over 103 documents produce 184 single-glyph headings, every one a digit
in a contents page's page-number column, no bare letter among them, and no short heading text lost
anywhere — so a drop cap and an index letter are both rarer than that count suggests, and the
clause's four calibration documents are four because the population is thin. Determinism: 878 documents, two runs
byte-identical.

**A third change measured beside these two is refused.** A caption ranking as no heading raises MHS
to 0.731960, and takes `01030000000036` from 0.4350 to **0.0000**: its only ranked line *was* its
caption, and one ranked line keeps every label at level 7, so narrowing it leaves the document
writing no `#` at all. `docs/OPEN-WORK.md` §4 carries it as a question for the owner.

`heading_inference_rule` moves `type-size-v8` → `type-size-v9` and `profile_sha256` with it.
`markdown_rule`, `html_rule` and `elements_rule` do **not** move: nothing in those projections
changed, and `ELEMENTS_RULE_V3`'s own contract sends a change to a reader rule it reads — the layout
units, the furniture, the headings, the figures — to the record's `profile_sha256` instead. The
`elements` view does change, on 693 of the 7,670 public documents and 10 of the private 201.

### A string is checked for escapes before it is copied

**The canonical writer branched on every byte of every string and key**, and nearly none needs an
escape: 22% of `extract`'s CPU on `nist-sp-800-53Ar5` at one thread. It now asks once, without a
branch per byte, and copies the string whole where none does. **No byte moves**: over 1,581
documents, `extract`, `markdown`, `html`, `elements` and `ground` hash the same before and after.

- **Measured** against a second copy of the old binary as the noise (nine interleaved rounds): `extract`
  of `53Ar5` at one thread −7.6% of the clock (noise −0.5%), `markdown` and `ground` on
  `nist-sp-800-37r2`'s saved artifact −4.7% and −5.9% (noise 0.0%). At twelve threads `extract` runs
  7.1% fewer instructions and its clock does not leave the noise, nor does `markdown --source`'s.
  [`memory-ceiling` §22](docs/measurements/memory-ceiling/README.md) has the readings and the two
  variants not taken.

### The Node SDK fingerprints an artifact of any size it accepts, and both SDKs do it faster

**`nodeGet` on a 247 MB artifact threw `RangeError: Invalid array length`**, and so did `ground` and
`locate` given the object rather than a path. The canonical writer pushed one array element per
character, and V8 refuses an array past about 134 million elements, which a 247 MB artifact passes
at under half the SDK's own 512 MiB ceiling. The text now leaves the writer in bounded pieces, and
`sha256Hex` hashes them without keeping them.

- **The bytes and the refusals are unchanged, in both languages.** 300,000 generated values in each,
  half of them carrying something c14n refuses, give the same bytes or the same error text before
  and after; and 288 artifacts the engine printed, every fixture and opendataloader-bench document
  but the three largest gate PDFs, come back byte for byte from both SDKs.
- **Each string is written by the platform** (`JSON.stringify`, `json.dumps`) after the checks that
  language's encoder would not make: a lone surrogate in Node, a non-string key or a float in
  Python. No dependency and no native extension is added.
- **Measured** on `nist-sp-800-37r2` (247 MB, 436,053 nodes), an Apple M4 Pro, Node 24.22 and Python
  3.13: `nodeGet` crash → 3.5 s; `node_get` 11.4 → 4.6 s, peak resident memory 7,517 → 3,932 MiB. On
  `nist-sp-800-207` (51 MB): 2.2 → 0.7 s and 2.5 → 1.0 s. `nist-sp-800-161r1` (326 MB) now reads
  through `nodeGet`, `locate` and `ground` too.

### A raised or lowered mark holds its line on an untagged page too (decision #186)

**Decision #131 kept a mark on its line on a page that declares no structure, and #185 did the
same inside a tagged element. Between them sat a page that declares no structure *and* sets one of
the runs bold**, where the mark still broke its line: `12`, `<sup>th</sup>` and the clause after
them came out as two or three blocks. Four hand-built reproductions isolate it — identical
`layout_unit`, parent, heading flag and geometry, differing only in `bold`, and the one with no
bold run was already correct. Two causes, either alone enough to break the line.

**Cause 1 — the mark pair asked a question about lines.** `script_continues` ended with
`&& body_line_continues(prev, node)`, whose unit filter is `!a.inferred_heading && !a.bold`, so a
bold run could not be half of a mark pair. That bold clause is right where it stands: it decides
whether two **lines** are one block, and keeps a bold line — a title, or a label at decision #47's
level 7 — out of the body around it. But the two runs in a mark pair are **not two lines**; they
are one line with a mark raised off its baseline, which is the only reason `on_different_lines` is
true of them. `mark_pair_shares_a_unit` is that test minus the bold clause, and decision #186 is
that difference. **`body_line_continues` is unchanged, so a bold line still keeps its own block**,
pinned by a regression case. The heading exclusion stays, for a reason the bold one does not share:
a mark beside a heading shares its unit and is no line of it (decision #131's own clause).

**Cause 2 — an unmeasured face read as a glyph of zero.** The rise is bounded at two glyphs of the
larger run, read from `pitch_reference`, which measures a `(font_id, font_size)` pair only where
**two** runs carry it. A face drawn once had no entry, the glyph read 0, and `2 * max(0, 0)` is a
bound nothing satisfies. Decision #185's remedy — borrow the other run's measure — does not
transfer, because here all three runs can be the only one in their own pair: bold digits, a smaller
raised cut, a plain clause. The glyph is measured from the run itself, its advance over the codes
it draws, the single sample `pitch_reference` declined to take a median of; that two-run bar exists
so a *document-wide* figure is corroborated before a word gap rests on it, and this bound asks only
how big the glyphs in these two runs are. Strictly a widening of zero, so no pair that joins today
can stop joining. `font_size` is not used, being the `Tf` operand that a matrix-scaling page sets
to 1.

**Measured.** 7,670 public documents in one list and 201 private. 131 public change and **`elements`
changes on none of them**, which is why `elements-units-v3` keeps its id; 66 refuse identically
either way. 2 private change — far fewer than #185's 22, because those documents arrive tagged.
**No document loses a character of its own text:** for all 133 changed documents the anchor map's
`source` bytes are byte-identical with `source_chars_emitted` and `source_chars_dropped` unchanged.
Two runs are byte-identical across 230 documents and three artifacts. 125 of the 131 fit "a mark
rejoining its line" mechanically and the other 6 were read: vector superscripts in a physics paper,
`y＝ax<sup>2</sup>＋bx＋c(a≠0)` reassembled on a maths workbook (63 lines → 51),
`NH<sub>4</sub>Cl＋NaOH` on a chemistry page (75 → 37), prime notation, a slide's footnote marker,
and a catalogue's marked label beside its order number — checked against that page's GFM table,
which is emitted separately. `script_continues`'s known vertical-text limit is widened by this
change, so all 8 changed documents holding CJK were read individually: every one is a formula or a
footnote marker, and none is vertical text.

**ParseBench v1 loses five pages of 2,078 and the owner landed it knowing that.**
`text_formatting`, `table`, `chart` and `layout` do not move at all and nothing anywhere rises;
`avg_content_faithfulness` moves `0.6750724244 → 0.6750693766`, 0.0005%. Each of the five is a
correct join: `May 14th @ 12:00 p.m.`, an author affiliation marker, a footnote caller before its
full stop, `-55 °F`, and a garbled OCR page that goes 513 lines → 481. On four the ground truth is
wrong in decision #185's way, writing a space either side of a raised digit the page does not draw.
On the fifth, `text_ocr__pretest`, **the ground truth is right** — one correctly joined sentence
with a degree sign — and the candidate's single line matches it structurally where three blocks did
not; it still cannot string-match, because the glyph stream carries a superscript zero where the
transcription carries `°`. The baseline's advantage there was a fragment that happened to match.
Recorded as the honest exception rather than folded into the other four.

`markdown-blocks-v16` → `markdown-blocks-v17`, `html-blocks-v16` → `html-blocks-v17`,
`elements-units-v3` unchanged, and `profile_sha256` moves with the first two. The study is
[`docs/measurements/raised-marks/186-2026-12-02.md`](docs/measurements/raised-marks/186-2026-12-02.md).

**A known cosmetic limit, left alone:** where all three runs are bold the line comes out as two
adjacent spans, `**12<sup>th</sup>** **from …**`, rather than one. CommonMark renders them
identically and no text is lost; keeping the span open across the mark is decision #131's clause
and widening into it was not part of this decision.

### A raised or lowered mark holds its line inside a tagged element (decision #185)

**A tagged element holding a superscript or subscript broke mid-line.** `12`, `th` and the clause
after them are one `/P` in one block element, and the projection wrote two or three blocks instead
of one line — so a résumé's `12<sup>th</sup>` lost its school and year to a separate block, a
footnote caller was severed from the sentence carrying it, and `CO<sub>2</sub> Sensor` came out as
three paragraphs. Decision #131 settled this for pages that declare no structure. The tagged path
had **two** holes of its own, and either one alone still breaks the line.

**Cause 1 — the rise fell between the only two tests the branch had.** `sequence_join`'s
same-element branch judged every pair either by `same_line`, which tolerates a **tenth** of the
font's median glyph, or by `stepped`, which calls a **whole** glyph the next line. A mark's rise
sits between them — 375 centipoints against a tolerance of 25 and a step of 250, measured — so the
clause after the mark was read as a new line inside the element, and `element_next_line` closes a
script's span at a line's end. The rise was also measured against `prev`'s own font, and for the
suffix-to-clause pair `prev` **is** the mark: a 10pt cut judging a 12pt line. A mark is by
definition set smaller than the text it rides on, so that holds the mark to its line and then
strands what follows. The bound is now two glyphs of the **larger** of the two runs, which is what
`script_continues` already does for the same rise on the untagged path.

**Cause 2 — the mark's font had no measure at all.** `pitch_reference` measures a
`(font_id, font_size)` pair only where **two or more** runs carry it, the corroboration bar `-v12`
set deliberately. A document that writes one ordinal draws that small cut **once**, so the pair has
no entry and the branch returned on its first statement, before reading any geometry. Returning
there closes the block, so the mark kept its own line and every run after it was stranded. Where
the mark is unmeasured the line is now measured by the run beside it — a run of the same line,
corroborated by the same two-run bar. A measured `prev` takes the path it always did, so the new arm
can only turn a refusal into a join and can never move a pair that joins today.

Cause 2 is also the explanation for an oddity the integration track reported: that a line's grouping
changed with the lines around it. A second ordinal anywhere on the page carries the cut over the
two-run bar, at which point the same line stops being refused for want of a measure and starts being
refused by cause 1 — a different broken shape, the same broken line.

**Measured.** 6,627 public documents and 201 private ones, compared by artifact content with the
identity fields stripped. 18 public documents change and 14 of them change in `elements`; 37 refuse
identically on both sides; **opendataloader-bench does not move at all**, nor do the integration
track's 82 fixtures. 22 private documents change, 21 of them résumés. **No document loses a
character of its own text:** for all 50 changed documents the anchor map's `source` bytes are
byte-identical across the change and `source_chars_emitted` and `source_chars_dropped` are
unchanged on every one. All 18 public diffs were read individually and every one is a mark rejoining
its line — a chemical formula, a squared unit in Japanese, footnote callers and definitions, a
heading's own marker, author affiliations. The defect was never résumé-specific.

**ParseBench v1 moves on one page of 2,078 and the owner landed it knowing that.**
`text_formatting`, `table`, `chart` and `layout` do not move at all, nothing anywhere rises, and
`text/text_multilang__japanese3` falls on five `text_content` metrics —
`unexpected_sentence_percent` 16/35 → 15/34, `avg_content_faithfulness` 0.6750754296 →
0.6750724244, a change of 0.0003%. **That page's ground truth is wrong**: it writes a space on both
sides of every raised digit — `25mm 2 (` and `1 mm 3 ` — where the page draws none, and tokenises
`25mm` and `mm` apart from their exponents. Three separate blocks, normalized, reproduce those
spurious spaces and one correct joined line does not, so the engine scored better before by
accident. Shown and accepted before the change landed, under the one exception the no-regression
rule admits.

`markdown-blocks-v15` → `markdown-blocks-v16`, `html-blocks-v15` → `html-blocks-v16`,
`elements-units-v2` → `elements-units-v3`, and `profile_sha256` moves with them. The study is
[`docs/measurements/raised-marks/185-2026-12-02.md`](docs/measurements/raised-marks/185-2026-12-02.md).

**Not fixed, and recorded rather than left implicit:** on an **untagged** page a bold run still
breaks its line at a mark. That path groups through `body_line_continues`, whose candidate filter is
`!a.inferred_heading && !a.bold`; measured on four hand-built reproductions, the one with no bold run
projects correctly and all three with one break in the same three shapes. It is a different site
with a different cause and a decision of its own, because the `!a.bold` filter is load-bearing for
the label tier (decision #47). `docs/OPEN-WORK.md` §6 carries it, with the unmeasured linux:x64
check.

### A tagged list item is read through a wrapper role (decision #184)

**The engine read a tagged list only where the producer put the item's text in the `/Lbl`, `/LBody`
or `/LI` itself.** `markdown::list_role` matched on the **innermost** role of a run's role path and
nothing else, so any element between the `/LI` and the text made the item a plain paragraph — in
Markdown, HTML and `elements` alike. Two shapes it missed are the common ones: **Chrome wraps every
block's content in a `/NonStruct`**, and **PDF 32000-1's own list example puts a `/P` inside the
`/LBody`**. The `item` field's own documentation named Chromium as the case it existed for, so the
rule anticipated this producer and missed it by one level of the tree.

The role path is now read **outward** from the innermost role: a `/Lbl`, `/LBody` or `/LI` settles
it, a `/NonStruct`, `/Span` or `/P` is passed over as stating no structure of its own, and **any
other role stops the walk**, because the run belongs to that structure rather than to the item — a
table cell or a figure inside a list item is not the item. Decision #166's refusals are unchanged
and are what keep this bounded: a list item still needs an `/L` above it, so a contents entry's
`/Lbl`, a `/Note`'s `/Lbl` and a heading carrying a list role all stay text, wrapper or no wrapper.

`elements` already walked the whole role path for `H1`–`H6` and for `/Caption`, which is why a
Chrome-tagged document's headings and captions were never affected and only its lists were: the
list case was the one delegated to `list_role`.

**Measured, on every document of every corpus rather than a sample — and the sample was wrong.**
Censuses of 300 documents each predicted that ParseBench-2 could not move, because all 313 of its
sampled list nodes sat directly under an `/LBody`. The full corpus disproves it: **13 of 4,296
ParseBench-2 documents change.** The prediction held for opendataloader-bench and nowhere else, so
the numbers below are whole-corpus content comparisons against the pre-change engine, with the
identity fields that moved by design (`profile_sha256` and the three rule ids) stripped, because
comparing raw artifact bytes would report that every document had changed.

| Corpus | Documents | Changed |
| --- | --- | --- |
| opendataloader-bench | 200 | **0** — none of them tags a list at all, so NID, TEDS and MHS cannot move |
| ParseBench v1 | 2,049 | 36 |
| ParseBench-2 | 4,296 | 13 |
| DocuShell's own fixtures | 1,112 | 77 — the Chromium-rendered resumes |
| The private corpus | 201 | 9 |

1,699 of the public documents are refused, with the **same** refusal on both sides, so no document
starts or stops being read. **No document loses a single character of its own text:** the engine's
anchor map labels every byte `source` or `syntax`, and the concatenated `source` bytes are
byte-identical on 124 of the 126 changed public documents and on 9 of 9 private ones, with
`source_chars_emitted` never falling and `source_chars_dropped` never rising. What changes is
syntax — the markers and the block spacing a list brings.

**The two exceptions are the same document, and it gains a character.** `text_simple__color.pdf`
emits one *more* source character and drops one *fewer*, because its `hyphenation-rejoin-dropped-v1`
census entry disappears: decision #160's hyphen join refuses to join across a list-item boundary,
and the engine could not see that boundary before. So the list defect was also deleting a hyphen
the document drew, on a page where the two halves straddle a list item, and this fixes that too.

`markdown-blocks-v14` → `markdown-blocks-v15`, `html-blocks-v14` → `html-blocks-v15`,
**This change makes ParseBench v1 worse, and the owner landed it knowing that.** It is the one
place in this repository where being right about a document and scoring well on a benchmark pull
apart, so the numbers are here rather than in a side note.

| Dimension | Metric | Before | After |
| --- | --- | --- | --- |
| `text_content` | `avg_rule_pass_rate` | 0.659096 | **0.658605** |
| `text_content` | `avg_normalized_order` | 0.607002 | **0.603246** |
| `text_content` | `avg_content_faithfulness` | 0.676481 | **0.675075** |
| `text_formatting` | `avg_rule_pass_rate` | 0.454198 | **0.452635** |
| `text_formatting` | `avg_rule_is_title_pass_rate` | 0.512607 | **0.511110** |
| `text_formatting` | `avg_rule_is_underline_pass_rate` | 0.402902 | **0.397155** |

`chart`, `layout` and `table` do not move. Sixteen examples moved in all, every one of them a
document the content comparison had already flagged, so the scorer is deterministic here and the
score ledger did its job; thirteen of eighteen example-dimension pairs fell.

**The worst case cannot be engineered away, and it is worth understanding before anyone tries.**
`text_simple__bamboo` — a restaurant menu — halves, `text_formatting` rule pass **1.0000 →
0.5000**, because `**LUNCHTIME MENU**`, `**STARTERS**`, `**MAIN COURSE**` and `**DESSERTS**` become
bullets. Its producer declares `Document > Part > L > LI > LBody > P` for every one of them, a
glyph at a time: the whole menu is tagged as one list. Honouring that is exactly what decision #166
requires — only roles the document declares, never read from a font or a prefix — so the engine is
faithful and the document is wrong about itself, while the benchmark's ground truth records what a
reader sees and is right about the menu.

**The guard that looks obvious is a no-op.** Refusing to make a heading a list item does nothing
here, because heading inference never runs on a document that declares its own structure, which is
precisely the population this decision affects: no run on that menu page carries
`inferred_heading`. Any discriminator that would save it must read boldness or shortness, which
#166 forbids. It was built, measured, and reverted rather than left in as dead code.

**One option remains unmeasured**, and `docs/OPEN-WORK.md` §4 carries it: refuse a list that spans
a whole page, on the ground that a producer who wraps everything in one `/L` has declared nothing.
That is structural rather than font-based, so it would be principled in form — but nobody has
measured what it moves, and it is not in this change.

`elements-units-v1` → `elements-units-v2`, and `profile_sha256` moves with the first two.
`MARKDOWN_RULE_BLOCKS_V14`, `HTML_RULE_BLOCKS_V14` and `ELEMENTS_RULE_V1` are renamed to match,
which is a breaking change to the library surface for a caller that named them.

### `--ocr` reads a scan stored as a CCITT Group 3 or Group 4 fax image (decision #178)

**The recognizer's rule id moves to `ppocrv5-mobile-v2`, and with it the `--ocr`
`profile_sha256`.** Every change since this recognizer shipped took the id as it stood, on the
grounds that no release carried it; 0.66.0 was published on 2026-11-26 and every release archive
carries this binary (`docs/35-OCR-SCOPE.md` §9), so `v0.66.0` ships `ppocrv5-mobile-v1`. Leaving
the id would let a `--ocr` artifact of a CCITT page made by 0.66.0, which holds a refusal, and one
made by this build, which holds the page's words, carry the **same** `profile_sha256` from the same
bytes. Artifacts from the two are now correctly non-comparable instead. The default profile does
not move: it pins no recognizer.

- **A page whose image is a CCITT Group 3 or Group 4 fax stream is decoded and read**, where the
  recognizer refused it `filter-not-decoded:CCITTFaxDecode` and the page gave no text. The filter
  is admitted only as the **last** filter, as a final `DCTDecode` already was, so a Flate wrapper
  before it is undone first and the same name before a Flate is still refused. `/K` selects the
  encoding — negative Group 4, zero Group 3 one-dimensional, positive Group 3 two-dimensional —
  and all three decode. The decoder's output is bits and nothing more: the rows are packed into
  the sample array they already are, and the colour space, the stencil-mask rule and `/Decode` are
  then applied exactly as they are to a one-bit Flate stream, so a CCITT `/ImageMask` and a CCITT
  `/DeviceGray` image take paths that already existed. `/BlackIs1` decides which bit a fax black
  run stores; it and `/Decode` compose.
- **`hayro-ccitt` 0.3.0 is the decoder**, Apache-2.0 OR MIT, with **no dependencies of its own**,
  no float anywhere in it, no features to turn off, and `unsafe` forbidden by a crate attribute.
  `ocr/`'s dependency graph grows by that one crate and nothing else; `cargo deny` needs no new
  allowlist entry. The assist binary already carries it through hayro. Decoding is integer
  throughout, so the same-bytes claim of `docs/35-OCR-SCOPE.md` §10.1 is untouched.
- **Four of the filter's seven parameters travel, and the other three are refusals or absences
  with reasons.** `/K`, `/BlackIs1`, `/EncodedByteAlign` and `/EndOfBlock` are carried, each
  defaulted by the engine. `/Rows` is not: `/Height` bounds the sample array the filter must fill,
  and a stream holding fewer rows is refused `stream-short`. `/EndOfLine` is not: the decoder reads
  an end-of-line code wherever one stands, so the flag selects nothing, and a field the decoder
  does not read must not look like one it does. **An image whose `/Columns` is not its `/Width` is
  refused `ccitt-columns-not-width:<columns>`** — `/Columns` is 1728 when `/DecodeParms` is absent
  (32000-1 Table 11), a CCITT bitstream carries no check bits, and a wrong row width still
  "decodes" to a plausible picture, so neither width may be guessed. A CCITT filter arriving with
  no parameters at all is refused `ccitt-parameters-not-read`, never defaulted: the engine fills
  every default in, so an absent one means the two ends disagree. A stream that does not decode is
  refused `stream-not-decoded` whole, with no row kept, because keeping the rows it managed would
  pad the rest and read a page with a blank band as the page.
- **JBIG2, JPEG 2000 and LZW stay refused by name**, each on a count rather than an omission. A
  census of every corpus, from `extract`'s own stderr reason line, found **CCITT on 217 pages**
  (10 across the public corpora, 207 in one private document), **JPEG 2000 on 73** (72 of them one
  private document), **JBIG2 on 2** across 5,525 public files, and **LZW on none of 7,702 files**.
  JPEG 2000 waits on its own decision because `hayro-jpeg2000` is not CPU-neutral as this
  workspace is built: it carries both wavelet modes in `f32` and takes the fused `f32::mul_add`
  only where `target_feature = "fma"` is set at compile time, which `ocr/` does not set, and the
  fused and unfused spellings differ on 200,999 of 800,000 samples over the 9/7 lifting constants.
- **Without `--ocr`, a CCITT page is now counted `ocr-not-requested`** instead of by a filter the
  recognizer no longer refuses, so its `scanned-page-not-recognized` detail changes and
  `representation_sha256` moves on the documents holding such a page. This is deliberate and was
  approved before the build: the page reads nothing either way in that lane, and the hint on
  stderr now offers `--ocr` for it, which is the true answer.
- **Measured** (`--ocr` unless said; network denied; ParseBench scorer 2.1.0, the baseline's own
  adapter byte for byte): comparing the `markdown` field of every document between this build and
  `adba2ac`, **the default lane moves on 0 of 7,832 sources** — ParseBench v1 2,037, ParseBench-2
  4,296, the private bug-finder corpus 992, opendataloader-bench 200, the DocuShell resume and
  fixture sets 141, office-resumes and financial-en 36, the private real-document set 130. Under
  `--ocr` it moves on 15 document-instances, 10 distinct documents, **every one a CCITT document
  the census had already named and no other**; `text_ocr__ger.pdf`, the one Group 3
  one-dimensional file in the public corpora, goes from no text to 3,746 characters.
  ParseBench v1's five dimensions, `--ocr`: tables 65.02 → 65.26, charts 17.30 → 17.30,
  content 79.38 → 79.73, formatting 53.84 → 54.19, layout 63.57 → 63.64. **Eight examples move
  and every one rises; none falls.** The largest are an insurance filing's table 0.0000 → 1.0000
  and a multi-column scan's content 0.0000 → 0.6192.
- **The three pages a decoder could reach that read text today** — decision #161's stray-text
  branch takes a page showing a few words over a scan, so such a page can be refused by filter and
  still read — all rise: the court letter's content 0.4053 → 0.7205 and formatting 0.0000 → 0.6071,
  and the fourteen-strip chart page's layout 0.3333 → 0.6667. On all three the default-lane
  Markdown is **byte-identical** and under `--ocr` the drawn text is still present **verbatim**
  with the scan's words beside it.
- **The default lane's digest moves if and only if the document holds a CCITT page.** Of 613
  documents that declared any unread-scan reason, exactly **15** moved, every one with such a
  page; the other 598 (JBIG2, JPEG 2000, soft-mask, colour-space, `ocr-not-requested`) did not,
  and nor did 400 sampled from the 6,912 documents that declared no reason at all. On the
  207-page scan in the private corpus the whole default-lane change is **3,312 bytes = 207 × 16
  characters**, the reason string shortening, and nothing else.
- **What it costs.** Decoding a 2550 × 3300 page at 300 dpi takes 7.7 ms and 1.8 MiB over the
  output raster, against 2.10 s and 161 MB for the recognizer's own read of the same page. The
  one place that adds up: the private corpus's 207-page fax-image scan, whose `--ocr` Markdown was
  previously the empty string, now reads 43.9 MB of text in **631 s** where it used to refuse in
  0.5 s. That is the recognizer's ordinary 3.0 s a page over 207 more pages, not a new cost class,
  and `--max-pages` remains the only bound a caller has on it; a harness with a 300 s limit will
  report such a document as a timeout.
- All eight lines of `ocr/tests/data/expected.jsonl` were re-blessed and the only difference on
  every one is the rule id, checked line by line. Four mutations, each caught.

### A content stream cut short by a failed check says so (decision #183)

`lopdf`'s zlib reader drops the output of the read that fails an Adler-32 check and retries raw
deflate **only when no read before it returned bytes**. So a stream whose check fails early comes
back whole, and one whose check fails later comes back cut — at exit 0, `complete`, with the page's
tail simply absent and nothing on the artifact to say it. Measured on a probe: a 1,000-line page
whose check fails read as **813 lines**, and said nothing.

That is now declared: **`content-stream-check-failed-short`**, document-scoped, carrying how many
content streams it happened to and how many bytes of decoded content the backend did not return.

**Declared and not refused**, which is the difference between this and decision #180. #180 refuses
a stream whose deflate data does not reach its end, because that data is gone. Here the data is
intact and reaches its end — every byte of it is recoverable — and what is short is only the buffer
`lopdf` chose to return. Refusing it would take away documents that read today; saying nothing hid
a fault that cost one measured 70,054-byte stream its last 123 of 1,900 text operations. So the
reader keeps `lopdf`'s bytes and the artifact carries the fact.

**What the text says, and what it refuses to say.** Known and stated: the check failed, on how many
streams, and how many bytes of decoded content did not come back — the deflate data inflates to a
length this engine measures, and the backend returned fewer. Not known and therefore not claimed:
what those bytes held. A content stream's bytes are operators, so a missing tail may be a page's
last paragraph, a single ruling line, or nothing that draws at all. It is not a count of lost text
and the detail says in as many words that it must not be read as one.

**Three outcomes where there were two.** `tagging::deflate_reaches_its_end` already re-ran the
decode to answer one question; it now answers the third as well, and the discrimination is
`lopdf`'s own two lines called with the same crate rather than replicated: `Ok` means the check
passed, an error with nothing read means the retry returns the whole stream, and an error with
bytes already read means those bytes are what the page is read from. Where that boundary sits is a
property of `flate2`'s buffering — measured on this build, between 20,150 and 40,300 inflated bytes
— and writing that number into the engine would have been a guess that rots on a patch bump.

The channel is two atomics on `ContentBudget` and one parameter on `content_operations`. All three
of its callers already hold a budget, so a page's own streams and a form XObject's are both
covered, and a classification's failed check cannot reach an extract artifact because `classify`
holds its own.

**Reach: zero documents, and that was checked rather than assumed.** An independent byte-level
census of every corpus here — 11,994 PDFs across fixtures, opendataloader-bench, two private sets,
the DocuShell eval samples and both ParseBench sets — finds **23 documents** holding a zlib stream
whose check fails. On none of them is that stream a page content stream large enough for the
backend to lose bytes: the one large instance, in the private 981, is an embedded **font program**,
and the other 22 hold streams of a few hundred bytes, which the retry returns whole. The A/B run
confirms 0 fires on all of them. A declaration that fires nowhere today is still worth having —
the fault is real, the probe shows it, and the next document carrying it will say so instead of
reading short in silence — but the owner should know the reach is zero and not guess at it.

**Proved as a declaration must be.** On the six probes, the only place it fires: every projection
byte-identical, every other limitation identical in content and order, nothing ever removed,
`profile_sha256` unmoved, and the affected page's Markdown the same 8,943 characters from the same
813 nodes, with its limitation list going from 13 entries to 14. Across fixtures (76),
opendataloader-bench (200), the private table-refusal set (58) and the sample (20): nothing added,
nothing removed, every other limitation identical, every projection the same.

**Still open, and the row in `OPEN-WORK.md` §6 is amended rather than struck.** Declaring the fault
does not fix it: the missing bytes are recoverable, because the deflate data inflates whole and
this engine measures that length before reporting the shortfall. Recovering them means inflating
the stream here instead of taking the backend's buffer, which is a reader change rather than a
declaration, and nothing has measured what it would move.

### A content stream that decodes in part is refused under all three filters, not one (decision
#180)

`lopdf` implements three stream filters and returns a **partial decode as a success** under each of
them. `decompress_lzw_loop` (`object.rs:1013`) hands `weezl`'s error to `warn!` and returns the
bytes it managed; `decode_ascii85` (`object.rs:1085`) does `break` at the first byte outside the 85
characters and returns what came before it. The reader checked `FlateDecode` and nothing else, so a
damaged `/LZWDecode` or `/ASCII85Decode` page read as a short page — `complete`, exit 0, no
limitation, a complete-looking read of a page nobody read.

**Both are now refused by name**, in the loop that already checked the first filter, and wherever
in a chain the filter sits — the input to a later filter is what the filters before it decode to,
which is what `[/ASCII85Decode /LZWDecode]` needs and what the census found on a real page.

- `tagging::lzw_reaches_its_end` asks `weezl` whether the codes reached their end-of-data code.
  `LzwStatus::Done` is *"No more data will be produced because an end marker was reached"*; `Ok` and
  `NoProgress` mean the input ran out first. Same decoder, same construction — MSB-first from a
  9-bit minimum, and `/DecodeParms` `/EarlyChange` read exactly as `lopdf` reads it, one dictionary
  for the whole chain.
- `tagging::ascii85_reaches_its_end` needs no decoder, only the grammar: whitespace, `z`, or one of
  `!`..`u`, to the end of the data.

**A refusal and not a limitation**, which is the same answer the deflate check has always given to
the same fault. Three filters, one fault, one answer; and a limitation would have to say how much
of the page went missing, which the engine cannot know — so it would be a claim it could not
support. A document that read before still reads: these checks can only refuse, never alter.

**What is deliberately still accepted**, because a check stricter than the decoder refuses pages
that read correctly today. A stream whose `~>` is followed by whitespace: `lopdf` strips the marker
only when it is the last two bytes, so it stops at the `~` — after every data byte, losing nothing.
Padding bytes after an end-of-data code: `weezl` says `Done` at the code. A missing end-of-data
marker: a `lopdf` warning, and the whole input is consumed as data. An empty stream: a page that
draws nothing. The trailing marker and the empty stream are each pinned by an assertion beside the
refusals; the other two are `lopdf`'s own behaviour, unchanged by this check.

**New dependency: `weezl 0.2.1`**, direct in `ethos-parser-pdf`. This is `flate2`'s argument one
filter further along — already in the graph as `lopdf`'s only LZW decoder, so the primitive costs
nothing new, and the one thing the bytes cannot tell the reader is a status only that decoder has.
MIT OR Apache-2.0, both licence files vendored in the crate. The coupling is pinned rather than
hoped for: `extraction.rs::the_lock_file_resolves_one_weezl_for_the_checker_and_the_decoder` fails
if `Cargo.lock` ever resolves two, because a checker decoding by different rules than the decoder
would refuse documents that read.

**Measured.** The defect's own census is the proof obligation: 57 distinct page `/Contents` streams
in 25 documents, across a private corpus, the two ParseBench sets and the DocuShell eval samples,
carry one of these filters — and every one of them decodes cleanly, so after the change every one
must still read.

Every one does. **105 documents were run before and after**: every file in every corpus this Mac
can reach whose bytes name either filter, which is the complete set the change can touch — the
loop that changed is entered only for a filter a stream declares, so a document that names neither
cannot reach it. **0 exit codes moved and 0 artifact bytes moved**, including the private corpus's
11 such files with all 42 of its streams, the DocuShell eval samples' 14 with 10, the two
ParseBench sets' 69, opendataloader-bench's 9 and the one in the owner's private document folder.
All 336 fixture artifact digests are identical. office-resumes stays 20/20 on all 23 checks and
financial-en is unmoved on all 24, per document, with every `markdown_sha256` and every exit code
identical to the `odlrep-b0` baseline. A Python reimplementation of both clauses, run over the same
56 stream occurrences before the engine was rebuilt, refuses none of them.

**And the recorded row this closes was wrong about the thing that kept it open.** It said *"No page
of any corpus here carries either filter"*, which made the hole look free to leave. It is not: 57
streams in 25 documents were exposed and only the damaged instance was absent. The corrected count
is in `OPEN-WORK.md`.

**Still open, now the last of its class.** A `FlateDecode` stream that loses content to a **failed
Adler-32 check** rather than to truncation is still read short: `lopdf`'s zlib reader drops the
output of the read that fails the check and retries raw deflate only when no read before it
returned bytes, so a stream failing on its first read comes back whole and one failing later comes
back cut. Refusing that would change the output of documents that read today, so the reader keeps
`lopdf`'s bytes — and the leniency now has a row of its own in `OPEN-WORK.md` §6, where it had
never been written down outside a rustdoc.

**One question left for the owner.** `weezl` is not named in `BackendIdentity::components`, the map
of crates whose versions decide a profile's output. The case for leaving it out: it has decided
every `/LZWDecode` page's text since the backend landed, is named by `backend.version = lopdf
0.44.0` the way `nom` and `encoding_rs` are, and this change gives it no new influence over what a
document reads as. The case for putting it in: the engine now calls it directly, and a bump that
moved `LzwStatus`'s meaning would change which documents are refused. Naming it moves
`profile_sha256` on all nine profiles and needs a full regeneration, so it is recorded rather than
taken.

### A Markdown or HTML projection names the profile that read the document (decision #179)

`docs/01-CONTRACT.md` §2 calls `profile_sha256` *"the identity that matters"* and makes it the
whole comparability test: **two artifacts are comparable if and only if it matches.** `markdown`
and `html` built it from `Profile::default()` — the **PDF** profile — whichever reader had produced
the record they were projecting. A DOCX projection and a PDF projection therefore carried one hash
and claimed a comparability neither has, and a consumer reading an office artifact's identity was
told the PDF default had produced it.

Both now carry **the record's own**, which is the rule `elements` and `ground` have always
followed. `elements.rs` says it in as many words — *"`profile_sha256` — the record's own, the
profile it was read under"* — so this is the last pair catching up, not a new rule. The record
states the hash, so there is nothing left to compute: the new route is infallible where the old one
had an error arm for a profile that would not hash.

**Two kinds of artifact change, both in one field.** An office document's Markdown and HTML now
name their own format's profile — eight formats, eight hashes, `379792194ca4…` for DOCX where the
PDF default's `aae976458cdc…` used to stand. And a PDF read with `--ocr` names `Profile::ocr_v0`'s:
measured, `markdown --source <pdf> --ocr` stamped `aae976458cdc…` over a record sealed under
`80ebd64f939e…`, which is the exact case §4 line 247 names — *"An OCR run has a different
`profile_sha256`, so its [artifacts are non-comparable]"* — contradicted by the artifact that run
emitted.

**What does not change.** The Markdown and the HTML themselves, the anchor map, the coverage
census, `representation_sha256`, `markdown_rule`, `html_rule` and `parser_version`: the projection
rule still comes from the running profile and is still named on the artifact, and
`parser_version` still names the build that projected. No representation, classification, extract,
grounding, elements or locations artifact moves a byte. The `markdown` MCP tool hands back the
Markdown text and no identity at all, so no byte of its reply moves either; it was changed because
it is the same constructor with the same wrong argument.

**Measured.** `ci/artifact-bytes.py` over every fixture in the tree, before and after: 32 of 336
digests move and they are exactly the 16 office documents' `markdown` and `html` rows. Every
`extract` row, every `ground` row and all 44 engine PDFs are byte-identical, and the same run with
`--identity-blind` is identical on all 336 — so the bytes that moved all lie inside the hash. Field
by field on all 32: one differing key, the same artifact length, 61 differing bytes inside the 64
hex characters, and the new value is the record's own every time. On the two office corpora,
scored per document against the `odlrep-b0` baseline, nothing moves: office-resumes 20/20 on all
23 checks, financial-en unmoved on all 24, every per-document `markdown_sha256` and every exit code
identical. That is the expected answer and it was checked rather than assumed — a scorer reads the
artifact's `markdown` string, and no scorer reads a profile hash.

**Still open, and named rather than quietly widened.** `locate` stamps `Profile::default()`'s over
the same records; `docs/26-LOCATE-SCOPE.md` §8 chose that by analogy with `MarkdownArtifact`'s, so
that analogy no longer holds and the row moves to `OPEN-WORK.md` §6. And the eight office profiles
still declare `markdown: false`, `html: false` and `markdown_rule: "not-run"` while the CLI projects
their records every day, so an office Markdown artifact now names a profile that says this
projection is not emitted. That contradiction is **older than this change and was hidden by it** —
stamping the PDF profile is what made the pair read as consistent — and resolving it would move
every office representation's bytes, so it is a decision rather than a defect fix.

### The tracks rule declares the candidates it refuses, and names the clause (decision #182)

**`tracks-table-candidate-refused`, the fourth refusal code of the set.** The other three table
rules have declared their refusals since the slices that shipped them; `whitespace-tracks-v16` —
which finds most of the tables this engine emits — declined in silence, so a page where the text's
own lines shared tracks and a clause of the rule rejected them read exactly like a page whose text
implied no grid at all.

**The census that asked for it** is `docs/measurements/table-refusals/A6-2026-12-01.md`: over
`opendataloader-bench`, ParseBench v1's `table` dimension and ParseBench-2's five table subsets,
189 documents hold a table in ground truth, emit none, and declare a refusal from
`unruled-align-v1` or `ruled-rects-v14` — a reason from a rule that was not the one that would have
had to fire — and on 187 of them this rule ran and said nothing.

- **The clause, not merely the fact.** `tracks::Refusal` carries one variant per clause of
  `accepted`: rows under the floor, a pair of rows the page does not make plausible, an empty cell
  in a pair, a list's bullets, a list or a table of contents in two columns, titles led to their
  page numbers, rows not at one pitch, columns of prose, no row order the page states — and
  `a grid the record cannot carry` for a candidate that stood and whose `build` returned `None`,
  which was the last silent drop in the rule. The 189 split into six causes needing six different
  fixes, so one undifferentiated "tracks declined" would have left the next reader as blind as the
  silence did.
- **`accepted` returns `Option<Refusal>` where it returned `bool`**, condition for condition in the
  same order, so what stands and what falls does not move. The three conditions its first branch
  tested together are now three branches, which is what lets the first two be told apart.
- **Grouped by clause, and per page by clause**, as the ruled builder groups: this rule grows a
  candidate wherever two lines share tracks, so a page can decline several, and the detail carries
  the count and the largest candidate per page — `page 1 (4 candidate(s), the largest 7x2)` —
  rather than one copy of the explanation per candidate. They are attempts, not regions, and the
  detail says so.
- **A candidate of one row is not declared.** A single line with two cells apart on it implied no
  grid; a code that fired on every page with two words on a line would carry no information, which
  is what was wrong with the blanket `unruled-tables-not-detected` that v1-S2 retired.
- **Not a confidence score** (`docs/01-CONTRACT.md` §9), as for the other three: the clause that
  declined and the candidate's size, never a grade of how close the lines came.

**A declaration and nothing else, measured.** Pre and post builds of this tree were run over every
document of every corpus that carries a table ground truth and over the private sets. The artifact
is byte-identical apart from `assurance.limitations` and the two digests that hash it —
`representation_c14n_sha256` on the artifact and `representation_sha256` on the `markdown` and
`html` artifacts that name the record they projected — and the `markdown`, `html` and `ground`
projections are byte-identical field for field with that digest set aside. `ground` is identical
outright: it carries no such digest. Every other limitation is identical in content and in order,
and `profile_sha256` does not move, because a declaration is not a rule and no rule id moved. No
score can move: every harness here scores the artifact's `markdown` string, and ParseBench's
adapter excludes `representation_sha256` from its ledger key by name.

**What it does not do.** It buys no score. The census ranks the prize elsewhere — recovering a grid
where the rules refused is worth TEDS 0.6666 → 0.8445 on `opendataloader-bench` with 26 fields up
and none down, +4.57 of ParseBench v1's table dimension and +8.13 of ParseBench-2's, and it is the
only candidate that cannot touch a document whose table already scores — and that change has no
implementation: three recorded prototypes each measured 0 of 11, and the blocker was that the rule
which would have to fire explained nothing. This is that blocker's fix. The measurement also
refuses one candidate outright: narrowing the chart rules gains every field on
`opendataloader-bench` and takes ParseBench v1's chart dimension from 17.2993 to 1.8144 and
ParseBench-2's from 17.9416 to 1.2076, because the chart dimension is those tables.

### Bytes appended past `%%EOF` no longer hide a document from the reader (decision #177)

PDF 32000-1 §7.5.5 makes `%%EOF` the last line of a file, so bytes after it are not part of the
document. `lopdf` finds the trailer by searching a file's **last 512 bytes** for that marker, so a
longer tail hid `startxref`, the trailer and the whole cross-reference table behind it, and the
engine refused the document `failed parsing cross reference table: invalid start value`. Measured
on a real one, found by the A4 investigation of the three refusals in the private corpus: 946
bytes of an HTML error page appended to a conforming 98,343-byte PDF, which `qpdf --check` passes
without a warning and which OpenDataLoader reads. Truncating the tail and changing nothing else
makes the engine read it, and the markdown text that comes out is **byte-identical** to what a
full `qpdf` rewrite yields — 19,909 characters, sha `7692da4ec804`.

**The tail is now dropped**, as a second bounded repair beside the 19-byte cross-reference pad of
v0.1 (`docs/01-CONTRACT.md` §8.1). The policy id moves to `pad-19-to-20-and-trim-after-eof-v1` and
`profile_sha256` with it; `pad-19-to-20-v1` keeps its own meaning, the pad alone, so a profile
naming it gets exactly what it got before, and `refuse` still restores v0. Every artifact from a
trimmed open declares `trailing-bytes-trimmed`, document-scoped, with the byte count — the same
three-way visibility §12 requires of the first repair, and for the same reason: a repaired open
that produced an artifact indistinguishable from an unrepaired one is the silent repair this
project refuses outright.

**Why it is safe, and why that is a smaller claim than the pad's.** Padding grows a file, so bytes
move and a cross-reference entry *is* a byte offset; five preconditions exist to prove nothing an
offset points at can move. This repair only removes bytes from the end, so the kept bytes are a
**prefix** of the bytes given and every offset addresses the byte it always did — asserted as a
prefix rather than argued. Three preconditions remain, each closing a way the claim could be
*untrue* rather than unsafe: a `%%EOF` must exist (a file stating no boundary is truncated, not
appended to), something must follow the last one (or the repair fires on a conforming file and
declares a limitation about nothing), and the tail must hold no `startxref` (dropped bytes
carrying cross-reference structure would be general recovery). The reload is the binding fourth:
the trimmed bytes must parse or the original error stands. The end-of-line terminating the `%%EOF`
line is the document's own and is kept.

**Neither repair can alter a document that reads**, and that is structural rather than measured:
both are reached only from the error arm of the first `load` in `Document::open_bytes`. It was
measured anyway — over the 200 opendataloader-bench documents, every prediction is **byte-identical**
to the run before the change, 200 of 200.

**The trim runs first, and that order was measured.** With it offered after the pad,
`tests/robustness.rs` took `synthetic/table-regular-grid` down from surviving `junk-after-eof`:
the pad left the tail, the trim left the 19-byte entries, and neither loaded alone. A document
needing both repairs now gets both and declares both. Bytes past `%%EOF` are not part of the
document, so dropping them first is a normalization rather than a guess — and every precondition
the pad states is about *the end of the file*, which means judging them against somebody's
appended noise judges them against the wrong file.

**The mutation suite tests its own claim now.** `tests/robustness.rs` damages every fixture six
ways and pins which mutants still parse. All 91 pinned survivors are `junk-after-eof`, justified
as *"bytes appended past `%%EOF` sit outside every offset the document declares. Nothing reads
them"* — true of the 34 bytes it appended, false of 946. The mutation appends **1024** bytes now,
past the window, and a new test proves the margin holds per fixture: before the mutation each
fixture's own `%%EOF` is inside the window, and after it, it is not. **The survivor count does not
move — 91 before, 91 after** — but the survivors are earned rather than missed. Run the raised
mutation against a build without the trim and **all 91 refuse — 0 survivors, measured** — which
is why the two halves landed together.

**What this does not fix, and will not until the backend changes.** The same investigation found
two refusals the trim does not touch. One is a hybrid-reference document where `lopdf` reads at
most one `/XRefStm` and takes it from the newest trailer, so a second one is skipped and 235 of
386 objects are invisible — the dangling `/StructTreeRoot` the engine then reports is a symptom of
that, and the cause is the backend boundary. The other is byte-level corruption of the trailer and
the document catalog, which no reader recovers: `qpdf` itself exits 2 on it and writes no file.
Both keep their named refusal, and `docs/CAPABILITY.md` now states the one supported retry —
a single `qpdf in out` pass, then parse the rewrite — along with what it cannot save. The engine
still rewrites nothing on a caller's behalf: an artifact binds to the bytes the caller holds.

## [0.66.0] — scans read with `--ocr`, forms and tables read as drawn, and large documents read faster

**A MINOR, because readers and both projections changed.** 173 commits since the `v0.65.0` tag
`26fe3ee` before this one, six of them merges, decisions #112 to #175. What it adds, by entry below:

- **Scans, read on your machine.** `extract --ocr` and `markdown --source --ocr` read a scanned
  page, or a PNG or JPEG image of a page, with `ethos-parser-ocr`, the recognizer every release
  archive now carries (#120): a page stored as several images (#156), a scan under a few drawn words
  (#161), a page scanned on its side or upside down (#153), a CMYK or indexed JPEG (#172), and a
  scanned form's fields as a table (#152). Photos are not read yet. Without the flag, a page the OCR
  trigger takes is counted under `scanned-page-not-recognized` (#132).
- **An assist lane, outside the engine.** `ethos-parser-assist`, also in every archive, renders
  pages and asks a model server you run, through the system `curl`; `extract --assist` and
  `--assist-answers` attach the model's replies as `Proposed` blocks, checked against the engine's
  own runs, and Markdown and HTML label them so (#143 to #150). No model ships, and engine-only
  output does not move.
- **Tables:** a header cell over several columns (#112), grids drawn in part, in pieces or with
  fills (#113, #114, #117), tables side by side (#115), currency signs and signed amounts (#116,
  #119), headers over labels (#118), a table the next page goes on with as one table (#142) without
  the header it repeats (#151), two columns written down the page (#173), and a border its rules
  close beside merged cells (#175); prose columns are no table, and a header set flush left heads
  figures set flush right (#127). A cell says when it is a header (#167), and HTML writes it `<th>`
  (#169).
- **Forms:** a check box's state and a field's label (#162), a form field as an element (#163), a
  filler's values beside their captions (#157, #164), and empty boxes written `☐` (#168).
- **Reading:** a page drawn turned is read upright (#155); strikeout and underline from the lines a
  page draws (#154, #171); headings from an appendix number or any script's digits (#174), from
  labels heading recurring sections (#140) and from one label heading a document (#159), and a
  heading a marked-content sequence sets word by word is one line (#141); marks and small pieces
  stay on their lines (#129, #131); tagged paragraphs keep their line breaks and list items stay
  items (#126, #128); dates beside a job read with it (#133); a line's last hyphen drawn alone
  closes its word up (#160); and a TrueType glyph its program names `Euro` reads `€` (#170).
- **Office files:** a DOCX paragraph is one block with its tabs and breaks (#130), and its headings,
  lists, tables, headers, footers and footnotes are read as declared (#136); a workbook's sheets and
  a slide's tables are tables, and a number shows as its format displays it (#135).
- **New outputs and flags:** `ethos-parser elements`, one element view of a document (#137), with
  captions and list items (#166), each table's rule (#165) and form fields (#163). `markdown` and
  `html` take, on request, `--drop-hidden` (#139), `--infer-lists` (#138), `--drop-furniture`
  (#134), `--unstyled` (#158) and `--keep-repeated-header` (#151); MCP and the SDKs do not offer
  them.
- **Speed:** on 12 threads, large documents read in about half the time with less memory, byte for
  byte: `nist-sp-800-53r5` `extract` 4.0 → 1.8 s and 2.3 → 1.4 GiB peak RSS, `markdown --source` 5.7
  → 3.5 s, measured against `67dae19`, not 0.65.0. On one thread `extract` takes a quarter to a
  third longer than before this work, for about 500 MiB less peak memory. Small documents read in
  the same time.
- **Install:** `install.sh` installs a release in one line on macOS and Linux, and the Linux
  binaries need glibc 2.35 or newer, where 0.65.0's needed 2.39.

**What a 0.65.0 consumer sees.** Markdown and HTML bytes change under `markdown-blocks-v14` and
`html-blocks-v14`, and default Markdown can now write `<u>`, `~~` and `☐`. The PDF profile moves
eleven rule ids — those two, `declared-font-codes-v5`, `form-annotations-v3`, `gutter-columns-v5`,
`line-units-v7`, `page-observations-v5`, `ruled-rects-v14`, `tagged-tables-v2`, `type-size-v8` and
`whitespace-tracks-v16`. Every profile gains two fields, `drawn_box_rule` and `recognizer`: the PDF
profile's `drawn-boxes-v1` and, without `--ocr`, `not_pinned`; the office profiles' `not_run` and
`not_pinned`. The DOCX, XLSX and PPTX profiles also gain `table_detection.office` and move with
their readers. `profile_sha256` moves, as it does every version: the PDF profile's is
`sha256:98b53e6b…`.

**The representation changes under the same schema version.** No schema version moves, and one
artifact is new, `ethos.parser.elements.v0` 0.1.0. `extract` adds `strikeout`, `underline` and
`read_beside` on runs, `drawn_boxes` and `turn` on pages, `header` on table cells, and `label` and
`state` on form fields; three `text_finding` values, `tiny-text`, `hidden-layer` and
`fill-matches-background`; the source media types `image/png` and `image/jpeg`; and new limitation
codes, among them `scanned-page-not-recognized`, `tiny-text`, `hidden-layer-text`,
`fill-matches-background-text`, `form-field-state-not-determinable` and four `office-*` codes. A
validator holding 0.65.0's closed objects or enums rejects these records.

**New coverage codes.** A consumer that checks them against a closed list must add the new ones: by
default `tables-joined-across-pages-v1`, `repeated-table-header-not-projected-v1`,
`drawn-boxes-written-v1` and, for a DOCX table used for layout, `layout-table-as-blocks-v1`; with a
flag, `flagged-text-not-projected-v1`, `list-items-inferred-from-markers-v1`,
`page-furniture-not-projected-v1` and `inline-styles-not-written-v1`; with an assist lane,
`replaced-by-proposed-page-v1` and the `proposed-*` codes. Nothing is removed: every flag and
subcommand of 0.65.0 is still there.

**Benchmarks,** scored as each leaderboard is scored today and measured on `caf1b7c`, whose Markdown
this release's matches byte for byte without `--ocr` on all 6,545 benchmark documents: ParseBench
52.33, 55.77 with `--ocr`; ParseBench-2 56.07, 59.00 with `--ocr`; opendataloader-bench 0.837, up
from 0.791 at 0.65.0, 0.006 of the rise from the adapter now asking for `--unstyled` (#158).
ParseBench's leaderboard was re-scored by its own harness on 15–17 November 2026, so 0.65.0's 50.79
came from a different scorer and is not set beside 52.33. Where each lane places is in
[`docs/BENCHMARKS.md`](docs/BENCHMARKS.md).

### `serde_json` 1.0.154: an invalid-UTF-8 error points at the bad byte

`serde_json` moves from 1.0.151 to 1.0.154. One change reaches what the engine writes: where a JSON
string holds bytes that are not UTF-8, its `invalid unicode code point` error gives the column of
the first bad byte, not of the string's closing quote. That text is the `message` of
`grounding-check`'s `invalid_json` report, and of the engine's own error on such input, so for that
input the column moves (49 to 46 on a 50-byte probe); the code, the path and the exit status do not.

Nothing else moves. The 638 PDFs of the identity set, at one thread and at the default count (3,820
rows each), the 80 office rows and the text of 6,545 documents are byte-identical to the parent
commit's binary. Canonical JSON is written by the engine's own serializer, not `serde_json`'s.
`serde_json` is not a crate the profile names, so no `profile_sha256` moves. The new `foldhash`
0.2.0 in `Cargo.lock` comes only with `preserve_order`, which only the core crate's tests turn on,
and even there `serde_json` keeps the standard library's hasher; it is not in the shipped binary.

### A drawn table whose border its rules close is read through its merged cells (decision #175)

A rate filing's form, a rating worksheet or a course grid often draws a heading row across every
column, which breaks each column line across it, and leaves its border out beside a row or two,
where the rules either side of that row run out to it. The ruled rule read a table through its
merged cells only where every outer line was drawn end to end, so such a table was refused and its
values read as prose or fragments. Folded into `ruled-rects-v14`, which no release carries,
so no rule id and no `profile_sha256` moves:

- **An outer line drawn across one band at least, every band it leaves out closed by rules, is
  drawn** in a grid read through its merged cells. A rule is drawn ink no thicker than a lattice
  line across the line it lies on; a fill's edge draws the band it runs along but closes no gap, so
  a table shaded in bands (opendataloader-bench `01030000000064`) still reads as before.
- **Such a grid stands with one column holding no text**, a form's blank column, where it has three
  columns or more; with two left empty it is a drawing or a form's boxes, and with two columns in
  all a list of labels, and is refused.
- **Not where a cell across columns leaves a column's gutter of white at a line it spans**: on one
  of its baselines, text ending by a column line and the next starting 12 pt or more past it are
  values set column by column in a row only rules divide — under a divided header, beside a ruled
  label column, in a band shaded cell by cell or across its width between rules, under a header a
  fill or a box draws the sides of — in any row, a value left blank or not. A form's heading or
  one-line answer, its words a word space apart, and a blank row stand. A run whose width the
  document does not carry is taken for a gutter.
- **Nor where a cell across rows sits on the baselines of the rows beside it in two of them**,
  however many of its rows it leaves blank: values set row by row down columns ruled only between
  them, the top or bottom left out beside them.

**A header row a form repeats inside such a grid is not flagged a header** by the ruled rule,
which flags no row inside its grid (a cell a tagged PDF's tree marks `/TH`, where tree and grid
agree, still is: decision #167): a rate filing's `Step`, `Operation`, … row under each section's
heading is a body row, `<td>` in HTML, where `main` read the sections as tables of their own,
flagged that row in each and wrote it `<th>` where it sat under a column group's head (four of the
six on `insurance_filing_tables/51abb0b9601cd8df_p4`, one of 13 ParseBench-2 pages); ParseBench's
table metric does not tell `<th>` from `<td>`, so no score moves.

**Measured** (against `main`, `bbb66e8`; default lane unless said; network denied; ParseBench scorer
2.1.0): ParseBench-2 55.90 → 55.99 (tables 49.98 → 50.52), with `--ocr` 58.76 → 58.85 (tables 51.71
→ 52.25); ParseBench unchanged in both lanes (one document changes, its score 1.00 both ways);
opendataloader-bench unchanged. 25 documents change (ParseBench 1, ParseBench-2 24), none
fabricated. The 878 tables `extract` reports on the 18 gate documents and on 12 tree-stripped copies
of them are unchanged. The private real-document set: no refusal, crash or timeout, Markdown and the
record's bytes unchanged on all 250 runs; its resumes unchanged. Peak memory on `nist-sp-800-53r5`
unchanged (+0.4% at 12 threads, 0.0% at one).

Fourteen new tests on made-up grids — a gap its rules close beside a heading row, and in each other
side; a heading set across the lines a word space apart, or crossing one inside a word, standing;
a heading a gutter apart in a grid drawn whole, one cell as before; a run of no known width taken
for a gutter; a gap only fills close, across rows and down columns,
the white band's cell holding one value; one empty column with and without the gap, and a column
of signs alone; two empty columns and none filled; one empty column of two; one or two rows ruled
across under a divided header, every value set or one left blank; values across a label column's
neighbours and across a white row between shaded ones, every value set or one left blank; values
set apart in a header under a fill or a box, in bands shaded across their width with rules between
the rows, and in a boxed body under a header whose side its rules close; values down columns
beside a bottom's gap; a heading and a blank row across beside the gap, standing. The test of a
table open at its sides holds, and with the merged cell's second value left blank. Each rule's
mutations caught.

### An appendix number and a number in any script's digits open a section (decision #174)

`heading_inference_rule` stays `type-size-v8`, unreleased, which takes the change in; the profile
does not move.

- **An appendix's number opens a section**: one capital letter `A`-`Z`, or a roman chapter
  numeral of `I`, `V` and `X` (`I` to `XXXIX`), joined to digits by full stops — `B.1`, `C.2.3`,
  a chapter's `II.1` — so a bold line opening with one needs only room above it to stand as a
  heading, as `3.1.` does. A paper's appendix set `B.3 Prompt Engineering` bold over its text,
  with room above, and it read as a bold label under its sibling `B.2`, a heading. **It ranks as
  an unnumbered heading does** (depth 1): its letter as often opens a name — `H.264`, `X.509`,
  `M.2`, `P.1` — set beside sibling headings it is no deeper than, so the number states no depth.
  `I.1` and `II.1` read alike. A code of other capitals is no number, so practice codes
  `CM.2.061` and `AC.1.001` read alike, as `LCD.2` and `AV.1` do.
- **A section number's digits are any script's decimal digits** (general category `Nd`, the table
  the assist guard already reads): `١.٢ عنوان`, `२.१ परिचय`, `１．２ 概要`, each stating its depth as
  `2.1` does. A superscript `²`, a fraction or a circled `①` is no digit.
- **A full-width form reads as its ASCII one** (U+FF01-U+FF5E): `１．２`, `Ａ．１`, `ＩＩ．１` and a
  chapter's `Ｉ．` read as `1.2`, `A.1`, `II.1` and `I.`, and a line mixing the two widths
  (`I．１`) as well, so a chapter and its subsections number alike in either width.
- **A line read right to left is read in its reading** (decision #54): the heading rule takes a
  line's text from each run as read, so an Arabic line drawn left to right as its glyphs sit opens
  with the number its reader starts it with — `١.٢ عنوان` ranks under `١ مقدمة` — and a year at
  its end, drawn first, opens no section; its closing full stop makes it a sentence. Built from
  the drawn order, the line had opened with its last word.
- **Only that.** A letter alone is no appendix number — `A. Smith`, `B Prompt` — nor a lower-case
  letter, a word (`Fig.1`) or a letter after the digits; a roman numeral closed by a full stop is
  still a number, as it was, so an initial `M.` reads as one. `core::assist::is_digit` becomes
  `#[doc(hidden)] pub` for the PDF reader, no supported API.
- **Known**: a name set bold with room above, `X.509 Certificates`, now stands as a heading, as
  `802.11 Wireless` already did. Where no line of a document ranked, its bold labels were
  promoted to headings (decision #159); one appendix-numbered heading now ranks, so they stay
  labels, as one numbered `2.1` already made them. A bold paragraph numbered in full-width digits
  and closed by `。` with room above reads as a heading, as one numbered `2` did: the sentence test
  knows `.` only. A number set a tab apart from its title reaches the rule joined to it
  (`2.1Prompt`), so it opens no section there, and the projection's number-and-title join
  (decisions #65 and #98) reads ASCII digits alone: `B.1` or `１．２` so set writes as two blocks
  where `2.1` writes as one, as before.
- **Expected to change** (`markdown --source`, default and `--ocr`, against the build before it,
  on every opendataloader-bench PDF and every ParseBench page whose Markdown opens a line with
  such a number, holds a non-ASCII digit or holds right-to-left text): opendataloader-bench, two
  papers' appendices, the census's gains — `01030000000195` `B.1` and `01030000000196` `B.3` to
  `B.5`, bold labels written `#`; ParseBench and ParseBench-2, `text_simple__temporal`'s
  `A.2 Notícias associadas`, a label written `#`. No other candidate page changes: no page of
  digits in another script, no right-to-left page and no roman-numbered one does.
- **Measured** (over decision #173; default lane unless said; network denied; ParseBench scorer
  2.1.0): opendataloader-bench 0.8349 → 0.8373 (headings +0.0088), default mode 0.8287 → 0.8310,
  `--ocr` 0.8306 → 0.8329; ParseBench-2 `--ocr` 58.90 → 58.91; ParseBench unchanged. Four documents
  change (two opendataloader-bench pages, one page in each ParseBench set), none down; the private
  real-document set and its resumes unchanged.

### Two columns written down the page, a number in every row, are a table (decision #173)

`table_detection.tracks` stays `whitespace-tracks-v16`, unreleased, which takes the change in; the
profile does not move.

- **Two columns the content stream writes down the page — every label, then every value — are a
  table where every row's second cell is a number**, beside a first column that names its rows: a
  letter in one cell at least, every letter of a script with letter case, and no running text. A
  rate sheet exported cell by cell writes its labels as one block and its values as another, and
  the row-order clause, which waived the order only for three columns or more, refused it:
  `Layer 1` to `Layer 4` beside their rates read as lines out of order.
- **Not a chart.** A chart's two value axes set level are numbers beside numbers, and a bar chart
  draws its bars, or a chart its gridlines, between its labels and its values: two columns stand
  only where the page draws no horizontal ink an em long or more starting in the gutter between
  them, from the first row's baseline to the last's — a bar drawn in a form, or rounded, included —
  and where the values do not step evenly, as an axis's ticks do whatever its other axis prints in
  place of a tick (`USD bn` over `30` to `0`) or on each (`$40M`), and in whatever marks it prints
  them — `(10%)`, `–10`, `4'000`, `100%*`, a decimal comma (`0,5`) or a full stop between
  thousands (`2.000.000`). Without the guards the census's rule read 27 ParseBench chart pages as
  tables, six of them bar charts that `bar-labels-v3` had read with their series named. A rule
  across the table, and one drawn down the gutter, keep it. And no run of the lines of two such
  columns refused as a chart's or a paragraph's stands on its own: a bar chart whose bars past its
  first few are each shorter than an em is read by `bar-labels-v3`, whole, where its tail stood as
  a table under the row above it.
- **Not a paragraph.** Each row stands on one line: a label that wraps is a paragraph's line set
  beside the numbers. And in a script with no letter case no line opens lower-case, so none reads
  as running text: there two columns written down the page stay text. Without these the A/B read
  a Japanese page's paragraph beside a chart's axis as a table, and an underlined statement's
  section labels and page number into the rows beside its amounts. Nor beside a paragraph set in
  capitals: fewer than one letter in twenty lower-case (a clause's `4(a)`, an ordinal's `1st`),
  half its lines a line of prose long.
- **Only that.** Two columns written row by row read as before; on a page of recognized text two
  columns still stand only as a form's fields (decision #152); a first column of numbers only, as
  limits beside factors written down the page, stays text, and so do values that step evenly, as a
  fee schedule's `$10` to `$40`. A bar chart whose every bar is shorter than an em draws nothing the
  ink guard reads, and reads as a table of its labels and values.
- **Expected to change** (`markdown --source`, against the build before it): ParseBench, six pages
  — five rate and credibility exhibits (`FBLB-134215544` p43, `SERFF_CA_random_pages 1` p2324 and
  p2526, the census's gains, and p2323 and p2326), and a layout page's list of major shareholders
  beside their percentages; ParseBench-2, seven — the same five, the insurance filing
  `f2195809587e31bc` p10 (the census's fourth gain: years and a total beside their counts) and the
  layout page again; opendataloader-bench unchanged. Under `--ocr` these pages change the same way.
- **Measured** (over decision #172; default lane unless said; network denied; ParseBench scorer
  2.1.0): ParseBench 52.24 → 52.33 (tables 64.53 → 65.00), ParseBench-2 55.93 → 55.98 (tables 49.98
  → 50.25); with `--ocr` 55.67 → 55.77 and 58.86 → 58.90 (tables 51.71 → 51.98). Thirteen documents
  change (ParseBench 6, ParseBench-2 7), none fabricated: two rate-filing pages go from 0 to about
  1.0, every record matched. One page down, a heading stacked into its header cell (localisation
  0.75 → 0.69). opendataloader-bench unchanged; the private real-document set unchanged; its resumes
  unchanged. QA round 3's narrowing changes no benchmark document in the default lane. Twenty-nine
  mutations, twenty-three more of the review's guards and seventeen of the third review's, each
  caught.

### `--ocr` reads a scan stored as a CMYK or indexed JPEG (decision #172)

The recognizer's rule id stays `ppocrv5-mobile-v1`, which no release carries; its identity and
the profile do not move. Without `--ocr` nothing moves.

- **A JPEG of four inks — `/DeviceCMYK`, or ICC-based with four components — or of a palette's
  indices is decoded and read**, where the recognizer refused it `colour-space-not-read:jpeg` and
  the page gave no text. Its samples are read as stored, through the colour space and `/Decode`,
  as a Flate stream's are. PDF 32000-1 §7.4.8 has the filter undo only the JPEG's own colour
  transform, so four components under Adobe transform 1 or 2 are YCCK, turned back to CMYK as
  libjpeg turns them (another transform is refused by name, as is a transform 1 segment placed
  after the frame header, which zune reads as YCbCr), and the inks an Adobe file stores inverted
  are its `/Decode`'s to turn. The Adobe segment is found as libjpeg finds it, past 0xFF fill
  bytes and stray bytes, before the first scan (QA round 2). MuPDF reads the benchmarks' three
  such pages to the same samples, within 6 of 255 where the two decoders round apart.
  `/DecodeParms /ColorTransform` is not carried: four components with no Adobe segment read as
  CMYK whatever it says (no benchmark image sets it to 1).
- **Sized from its header before it is decoded.** A frame other than its dictionary's is refused
  `image-size-mismatch` and one past the 512 MiB `image` allows a gray or RGB JPEG is refused
  `stream-not-decoded`, as theirs is, so a 10 KB PDF can no longer make the recognizer allocate
  8 GB (QA round 1); a `/BitsPerComponent` other than 8 is refused `bits-per-component-not-read`.
- **A JPEG its decoder panics on is refused, not the document.** zune-jpeg 0.5.15 panics on some
  valid JPEGs, such as one whose later component is sampled finer than its first. The panic
  stopped the recognizer, and with it the whole document under `--ocr`, for gray and RGB JPEGs
  before this decision too. That page is now refused `stream-not-decoded` and the rest of the
  document is read; the panic is not written to stderr, which the engine reads only once the
  recognizer stops (QA round 2).
- **Only that.** Gray and RGB JPEGs read as before. A JPEG whose components its colour space does
  not hold — two or three under CMYK, even where an Adobe segment labels them CMYK or YCCK, any
  number but one under a palette — is still refused by name.
- Decoded by `zune-jpeg`, the decoder `image` already runs for gray and RGB JPEGs, now named in
  `ocr/Cargo.toml` to reach the samples as stored: the lockfile gains no crate.
- **Expected to change**, both ParseBench sets with `--ocr`: three pages, each in both — a court
  order whose small indexed JPEGs kept its whole composed page from being read, a list of species
  stored as an Adobe YCCK JPEG, and a page that is one CMYK emblem, read to no useful word. One
  opendataloader-bench page's CMYK image is now read and holds no word: its Markdown is unchanged
  and its record no longer counts the page under `scanned-page-not-recognized`.
- **Measured** (over decision #171; default lane unless said; network denied; ParseBench scorer
  2.1.0), with `--ocr`: ParseBench 55.62 → 55.67 (content 79.13 → 79.38), ParseBench-2 58.79 → 58.86
  (text 63.90 → 64.06, formatting 81.16 → 81.43); opendataloader-bench `--ocr` unchanged; the
  default lane changes on none of the 6,545 documents; the private real-document set unchanged.
  Forty-one mutations, each caught.

### A whole bold, underlined line is written `**<u>X</u>**` (decision #171)

`markdown_rule` stays `markdown-blocks-v14`, unreleased, which takes the change in; the profile
does not move.

- **A Markdown line whose text is all one span in bold and underlined, with nothing else on it, is
  written `**<u>X</u>**`**, the bold outside the underline, where decision #154 wrote
  `<u>**X**</u>`. The same markers in another order: the text, its anchors and every segment are
  as before. A reader that takes a line opening and closing with `**` for a bold title, as
  ParseBench's title and bold rules do, now takes it.
- **Only that.** A span on part of a line keeps `<u>**x**</u>`: two bold spans side by side
  mid-line would run into `****`. So does a line whose bold stops short of its underline or whose
  emphasis changes inside it, a struck one (`<u>~~**x**~~</u>`), an underline with no bold, and a
  line whose text holds a `*`, which would pair with the outer `**` and leave no bold, or closes
  with `\`, which would escape `</u>`.
  HTML keeps `<u><strong>`, and `--unstyled` writes no mark either way.
- **Measured** (over decision #170; default lane unless said; network denied; ParseBench scorer
  2.1.0): ParseBench 52.20 → 52.24 (formatting 51.53 → 51.72), with `--ocr` 55.58 → 55.62
  (formatting 53.65 → 53.84); ParseBench-2 and opendataloader-bench scores unchanged. 250 documents'
  Markdown changes (ParseBench 64, ParseBench-2 185, opendataloader-bench 1), every change this
  reordering; 12 documents of the private real-document set, the reordering alone; its resumes
  unchanged. Nineteen mutations, each caught.

### A TrueType glyph its program names `Euro` reads as `€` (decision #170)

`text_code_rule` moves `declared-font-codes-v4` -> `declared-font-codes-v5`, so `profile_sha256`
moves.

- **A symbolic simple TrueType font with no `/Encoding`: a code its `/ToUnicode` declares `¤`
  (U+00A4) reads `€` (U+20AC) where the font's embedded program names the glyph that code selects
  the euro sign**: the glyph its Mac Roman cmap (1,0) selects, whose `post` name reads `€` by the
  glyph-name rules a `/Differences` name is read with (`Euro`). Mac OS 8.5 put the euro sign at Mac Roman's 0xDB, where PDF 32000-1
  Annex D.2 keeps `currency`; a page macOS Quartz wrote declares `¤` for its subset program's
  `Euro` glyph, and every amount on it read `240 ¤` where the page shows `240 €`.
- **Only that.** No other character is replaced, a code the map declares anything else keeps it,
  and a font that is not TrueType, embeds no program or has no Mac Roman cmap keeps `¤`, as does a
  program with a (3,0) cmap, which a symbolic font's code goes through first (PDF 32000-1
  §9.6.6.4). The rule reads only the shape §9.6.6.4 reads by the code alone, with no `/Encoding`
  to read by name instead; any other shape keeps `¤` by choice, not because its glyph is known to
  differ. §9.6.6.4 and Ghostscript read a symbolic font with an `/Encoding` by the code, but MuPDF
  reads it by name. A nonsymbolic font is read by name: a full system font's (3,1) cmap gives
  U+00A4 its `currency` glyph, and viewers draw `¤`. Viewers draw `Euro` for a nonsymbolic
  `/MacRomanEncoding` font whose program has only (1,0); it is left out because no benchmark page
  has the shape and the same font without a `/ToUnicode` reads `¤` through the `MacRomanEncoding`
  table, which is unchanged: 0xDB with no `/ToUnicode` still reads `¤`, as Annex D.2 gives it. The
  run is not declared apart; the profile's rule id names the reading.
- **Measured** (against `main`, `bbb66e8`; default lane unless said; network denied; ParseBench
  scorer 2.1.0): ParseBench 52.18 → 52.20 (formatting 51.43 → 51.53), ParseBench-2 55.90 → 55.93
  (text 57.58 → 57.78); with `--ocr` 55.56 → 55.58 and 58.76 → 58.79; no dimension down. Five
  documents in each ParseBench set change, each by `¤` → `€` alone; opendataloader-bench unchanged.
  The private real-document set's Markdown unchanged on all 250 runs (the record's bytes move on
  244, by the profile's rule id); its resumes unchanged. Thirteen mutations, each caught.

### HTML writes `<th>` where the record states a header cell (decision #169)

Decision #167 put a `header` flag on a table record's cells — a tagged `/TH`, a cell of a DOCX
table's `<w:tblHeader/>` rows, a cell of the row a geometric rule read as its table's header — and
left both projections as they were. HTML now reads it, and so does one Markdown count:

- **A flagged cell is a `<th>`**, wherever it stands: in a header row, and as a row header down a
  column of the body.
- **The leading rows of flagged cells are a `<thead>`**: each row holding a cell, and every cell
  starting in it flagged, with a row of the table under them. A table every row of which is
  flagged writes its `<th>` cells with no `<thead>`, as there is no body for them to head; and the
  header the record declares stops above the last row a merge in it reaches past, so it cuts no
  `rowspan`. Decision #99's header, read from a column group's spans, stands: a table takes the
  more rows of the two, and where decision #99's is the more it is not yet cut so (a follow-up).
- **Markdown counts `gfm-row-zero-separator-v1` only where row 0 is no header the record
  declares.** Where it is, GFM's delimiter row says what the document said. Not a byte of the
  Markdown changes; the `markdown-table-spans-flattened` limitation says so, where it said the
  projection reads no cell's `header`.
- **A tagged `/TH` citing no content is a header on a drawn grid too**, where the detected cell
  at its position holds no run: a blank top-left corner, flagged on a table read from the tags,
  was not flagged on the ruled grid the same tags describe, so its row was no `<thead>` there, and
  in `elements` the body cells under it now name its header cells (`column_headers`). A `/TH`
  whose marked content wraps nothing counts as citing none. Such a `/TH` has no content to check
  its pairing by, so it is carried only where another of the table's tagged cells has its content
  in its detected cell; a grid paired with the wrong table of its shape gets no flag from it.
  Folded into `tagged-tables-v2`, unreleased (decision #167).

`html-blocks-v14`, `markdown-blocks-v14` and `tagged-tables-v2`, unreleased, fold it in;
`profile_sha256` does not move.

**Measured** (against `main`, `bbb66e8`; default lane unless said; network denied; ParseBench scorer
2.1.0): ParseBench and ParseBench-2 unchanged on every dimension in both lanes; opendataloader-bench
unchanged. Markdown changes on none of the 6,545 benchmark documents; HTML on 1,055 (ParseBench 263,
ParseBench-2 785, opendataloader-bench 7), the header cells this decision writes. The private
real-document set: no refusal, crash or timeout; Markdown unchanged on all 250 runs; the record's
bytes change on 216 (the limitation's new text); its resumes unchanged.

Tested on a header row, a row header, a row flagged in part, every row flagged, a row holding no
cell, a hole in a header row, a merge a header would cut, merges carried from row to row, a header
read from spans beside one the record declares, a table joined across pages with its repeated
header left out and kept, a tagged PDF retagged `/TH` through the CLI, its drawn grid's corner left
blank among them, and an empty `/TH` whose marked content wraps nothing or whose table is paired
with the wrong grid; twenty-eight mutations, each caught by a failing test.

### A README with badges, a flow diagram and benchmarks beside parsers of its kind

- The README opens with status badges (CI, release, licence, toolchain, platforms) and what the
  engine is: no AI model, offline, byte-identical output, no AGPL dependency.
- A flow diagram, `docs/images/how-it-works.svg`, shows a file's way from its bytes through the
  engine's rules to the record, and from the record to each output, with the recognizer and the
  assist model drawn outside the engine.
- The quick start runs on the reader's own document and says `--drop-hidden` and `--ocr` need
  0.66.0. The sample page stays as an optional try, with the Markdown it prints. The overlay
  picture is gone, and `docs/images/overlay.png` with it.
- The benchmark numbers are re-measured on `caf1b7c`, after decisions #160 to #175 (the assist
  column on `0f6c8a3`): ParseBench 52.33 for the engine and 55.77 with `--ocr`, ParseBench-2 56.07
  and 59.00, opendataloader-bench 0.837 (0.8373, 6th of 13). ParseBench is shown beside the nine
  open-source local parsers on its leaderboard, and as the count of its 148 hosted-service and
  AI-model rows each lane scores above: 36 for the engine, 43 with `--ocr`, 80 with the assist
  model. Each lane's place on the whole leaderboards stays in `docs/BENCHMARKS.md`.

### A form's empty boxes are written `☐` beside their options (decision #168)

A form drawn on the page draws its check boxes as small square outlines, and nothing read them:
`Yes` and `No` came out with nothing to say a box stood before either, so a program reading the
Markdown could not tell an option from a sentence. Each page's record now carries `drawn_boxes`,
under the new `drawn_box_rule` `drawn-boxes-v1`, and both projections write `☐` beside the run
each box is drawn by:

- **A box** is a painted path of rectangles and axis-aligned lines, four to sixteen points a side
  and at most a third longer one way than the other, outlined where a reader sees it (a white fill
  alone, or a white or dashed outline, draws none), abutting no other such square on its row or
  column — a comb's cells, a grid's. It is empty: no run's glyphs are set in it, and no other path
  a reader sees, a coloured fill or a placed image among them, crosses its inner area. A tick or a
  cross makes it none: a glyph is a run, written where #157 reads it.
- **Its run**: the line is the baseline nearest the box's bottom among the runs within forty
  points of it across; where a run of that line is drawn across the box, the box sits in text and
  binds nothing; otherwise the run of that line whose ink ends nearest it, within forty points
  either side, takes it — `☐ Yes` where the box stands before it, `Signature ☐` after. A run's
  extent is its ink's, short of its leading and trailing whitespace. A binding by distance on one
  line: it names no option and claims no state.
- **A widget over it**: extraction drops a box half or more of which a form widget covers where
  the widget states its check box on, or a state this engine cannot tell; the widget says what the
  field holds. One stating it off, or stating no button type, leaves the box.
- **On the wire**: `{rect, beside, side}` on the page record and on `extract`'s page, omitted
  where a page draws none; the seal refuses a box off its page or beside no text run of its own.
  Markdown and HTML write `☐ ` or ` ☐` as syntax, counted as `drawn-boxes-written-v1`; no byte of
  it inverts to a node. `markdown-blocks-v14` and `html-blocks-v14`, unreleased, fold it in.
  `profile_sha256` moves. A page outlining more than 500 such squares, or whose search passes its
  step budget, reads none; each search reads only what lies near its box.
- **Known limits**: a box drawn as four separate lines or with rounded corners is not read; a box
  with an inline image inside it, and one under a checked widget whose button type the file does
  not state, read as empty; a white fill alone inside a form XObject, a square the clip hides and
  one in a hidden layer read although no reader sees them; a run whose advance holds wide `TJ`
  spacing reads wider than its ink, and a box against it can bind nothing; a superscript set
  between a run and its box is written after the box; a chart's legend key drawn as an unfilled
  square reads as a box (ten chart and layout pages of ParseBench's, none scored differently). A
  box set inside a bold line closes the bold and opens it again after the box.

**Measured** (default lane unless said; network denied): ParseBench-2 55.67 → 55.94 (scorer
2.1.0: 55.64 → 55.90), forms 69.86 → 71.51 (2.1.0: 69.72 → 71.25), `--ocr` 57.96 → 58.23; every
other dimension, ParseBench 1 in both lanes and opendataloader-bench in both modes unchanged. 117
filled-form pages up and 9 down — each down a box written `☐` before an option whose filler's `X`
#157 writes on a line of its own before it, which the scorer reads as the box's — and 25 blank
fillable forms up, none down. Boxes: 1,455 on 180 of ParseBench-2's 500 form pages, 535 on 44 of
its 100 fillable forms, 32 on three of the eight gate documents (the W-9, Schedule D and a NIST
security-categorization form), none on opendataloader-bench's 200. The private set: no Markdown
changed on 250 runs, no new refusal, crash or timeout.

Tested on the rule's own cases and on a two-page form, a two-column page read out of stream
order, widgets on, off, untyped and brushing, an image tick, and the W-9's classification boxes;
thirty-two mutations, each caught. Reviewed three rounds: the first found boxes set inside a run's
text, bound to the line above, and under ticked widgets; the second found the line chosen from
another column and boxes lost under untyped widgets; the third, a grey badge set against a box
making it a comb's cell; each was fixed and tested before the run.

### A table's header cells, as the document or its rule states them (decision #167)

A table record said nothing about which of its cells were headers, though a tagged document says
`/TH`, a DOCX table marks the rows it repeats as its header, and the whitespace rule had already
read a header band or group row: a program had to guess a header from the first row. Each cell now
carries `header` where the record states one:

- a tagged `/TH` — on a table read from the tags, and on a table a detector found where the tags
  describe the same grid and the detected cell holds the marked content the `/TH` cites, or holds
  none where the `/TH` cites no content the page draws and another cell's content confirms the
  pairing (a blank corner; decision #169).
  `tagged-tables-v1` → `tagged-tables-v2`; `profile_sha256` moves. On the
  gate, `irs-fw9` carries 6 such cells, `nist-sp-800-207` 35 and `nist-sp-800-218` 142;
- a cell of a DOCX table's leading rows marked `<w:tblHeader/>` (a marked row below an unmarked one
  is no header, as Word repeats none), folded into `docx-tbl-v1`;
- a cell of the row a geometric rule read as its table's header: the header row set above a ruled
  grid (decision #74, folded into `ruled-rects-v14`) and the whitespace rule's header row and group
  row, a header set on several lines among them (decisions #96, #112, #118, folded into
  `whitespace-tracks-v16`).

False everywhere else, which is no claim that the cell holds data. In the element view each cell
carries its record's `id` and `header`, and each cell that is no header names the header cells over
it by id, as HTML's table model reads a table: `column_headers`, the cells of the nearest run of
all-header rows above it whose columns meet its own (so a header a table repeats part way down heads
only the rows under it), and `row_headers`, the other header cells before it whose rows meet its own
(folded into `elements-units-v1`). An empty header cell heads nothing, as in HTML's model. A crafted grid whose header lists would pass sixteen steps a cell (and a thousand more) binds none and says so with `headers_unbound`; its cells keep their flags. `extract`'s detected and tagged cells carry the flag too. Markdown and HTML
do not read it: `<th>` and GFM's header row are unchanged, and so is the Markdown and HTML text of
every benchmark document (decision #169, above, writes `<th>` from it). Twenty-seven mutations, each
caught.

### A declared caption and list item are labels of their own (decision #166)

The element view settled a tagged `Caption`, `LI`, `Lbl` and `LBody` as `text`, and a DOCX
paragraph's declared numbering too, so a program could not find a document's captions or list
items without reading the representation's role paths. A unit that opens with a tagged `Caption`
is now a `caption`, and one that opens with a list item exactly as both projections read one — an
`L` above it, read at its innermost role, or a DOCX `<w:numPr>` — a `list-item`; a contents entry's
or a note's `Lbl`, a `Title`, and a unit that only goes on into a caption or an item stay `text`.
Every one is a role the document declares, and none is read from a font, a prefix or a bullet (P14
stands). Folded into `elements-units-v1` and schema
`0.1.0`, which no release carries; no other output changes.

### A table element names the rule that read it (decision #165)

The element view's `table` grid did not say how its table was found, so a program could not tell a
grid the page drew from one read off aligned whitespace, one the document tagged, or one read from
a chart's printed values. Each grid now carries `detection_rule`, copied from its record: a chart's
table says `bar-labels-*`, `point-labels-*` or `slice-labels-*`, a data table its own rule. A table
going on into later pages carries its first page's; the records it names under `continued` keep
their own, which may be another page rule (a drawn grid going on as aligned whitespace), never a
tagged, chart or office one. Folded into `elements-units-v1` and schema
`0.1.0`, which no release carries; no other output changes.

### A filler's value names the caption it was read beside (decision #164)

Decision #157 reads a form filler's values — text drawn over the page after its own, in fonts of
its own — beside the captions they answer, by moving them in reading order; the pairing itself was
never written down, so a program had to re-derive it from where the words fell. Each such run now
carries `read_beside`, the node id of the run of the page's own it was read beside: the caption on
its row it was read after (or, for a value set under its caption, the last run of the line above),
or the option a mark ticks. A binding the reading-order rule made, never a reading of what the
words say; the seal refuses one that names no other text run on the same page.

- On `extract`'s runs and the record's text runs; omitted on every other run. Folded into
  `gutter-columns-v5`, which no release carries. No projection reads it, and the Markdown and HTML
  text of every benchmark document is unchanged.
- On ParseBench-2, 5,643 bindings on 309 documents. Where a page draws its own words in fragments,
  each in a font of its own (#157's known limit), an anchor can be a fragment of a word.
- #157's trade re-measured on this base: without its five-word caption limit, ParseBench-2 forms
  read 69.86 → 70.08 (2.1.0: 69.72 → 69.94) and the overall 55.67 → 55.70, many filled forms up a
  little and one down 0.034, no other group moving. The limit stays, as #157 chose it: it guards
  against pull quotes and figure labels drawn last, which this benchmark does not hold. Whether to
  lift it is the owner's call.
- Tested on `drawn_last`'s own cases (a value after its caption, under its line, a mark before its
  option), a two-page flat form whose bindings must name each page's own nodes, the seal (no node,
  itself, another page, another kind) and a right-to-left value's reading; nine mutations, each
  caught; reviewed twice (QA found a pattern edit that would have dropped a bound run's
  right-to-left reading, fixed before commit).

### A form field is an element, with its name, label, value and state (decision #163)

The element view listed a form field's node under `omitted` (`form-field`): a consumer reading
elements to fill or check a form saw none of its fields. Each form field node is now an element
labelled `form-field`, its `form_field` carrying the field's `name`, `label`, `field_type`, `value`
as the document wrote it and a check box's or radio button's `state` (decision #162), each copied
from the node. **No `bbox`**: a field's declared rectangle is where a viewer draws it, not ink this
engine measured, and an element's box is always a measured one. The element's `text` is the node's
— its value as text, which every widget of a radio group shares, so `state` is what says which is
on. A field sits after its page's text, at its node. The `form-field` omission reason is gone.
Folded into `elements-units-v1` and the elements schema `0.1.0`, which no release carries. No
other output changes.

### A check box's state and a field's label, as each widget states them (decision #162)

A form field node said what the field's `/V` was, and a radio button's widget inherited its group's
value, so which button of a group was on could not be told, and a check box whose value was absent
said nothing about the box at all. Each widget now carries two more facts it states itself.

- `state`, on a check box or radio button (a `/FT /Btn` widget that is not a push button):
  `checked`, with the state's name, where the widget's own `/AS` names a state its own `/AP /N`
  draws (an entry that is a stream) other than `Off`; `unchecked` where `/AS` is `Off`;
  `not_determinable` with its reason — `no_appearance_state`, `undeclared_appearance_state`, or
  `undecodable_appearance_state` for a name that is not UTF-8, which read lossily could make two
  options one — otherwise, counted in the new document-scoped limitation
  `form-field-state-not-determinable`. `/V`, the field's value that every widget of a radio group
  shares, is not read in its place; never a third state.
- `label`, the field's `/TU`: from the field the widget belongs to — the widget itself where it
  carries `/T` or `/TU`, else its own parent — and never from a group above it. Read strictly, as an
  outline title is: bytes that do not decode leave it absent, counted in
  `form-annotation-text-undecodable`.
- The nearest `/Ff` decides a field's flags, an explicit 0 included; v2 read past a 0 to an
  ancestor's flags, so a check box under a push-button parent read as a push button.
- `form-annotations-v2` → `form-annotations-v3`; `profile_sha256` moves. `extract` changes only on
  documents with form fields; the element view carries both since decision #163, and the Markdown
  and HTML text of every ParseBench, ParseBench-2 and opendataloader-bench document is unchanged.
- Tested on made-up forms: each state, indirect `/AS`, `/AP` and `/N`, `/N` a single stream, a
  down appearance only, a null entry, a non-UTF-8 name, a radio group, an inherited push button and
  an explicit 0 below it, a text field, an untyped widget, a group's label, a nameless field's and a
  merged widget's label, an undecodable label, and a profile without form fields. Sixteen
  mutations, each caught. Reviewed twice.

### Large documents read in about half the time and 40% less memory, byte for byte

Measured on `nist-sp-800-53r5` (492 pages, 1.15 million nodes) with a profile: of `extract`'s 4.2 s,
about 2.5 s ran on one core after the pages were read — `seal`'s canonical walk of the payload
(1.65 s), its structure check (0.47 s) and the hash (0.3 s) — while the pages themselves took about
0.3 s on twelve. Every output is unchanged: `extract`, `markdown`, `html`, `elements`, `ground` and
`markdown --source` hash the same on 638 PDFs (the gate's 8, opendataloader-bench's 200 and every
tenth ParseBench-2 document), at one thread and at twelve.

- `seal` canonicalizes a large payload's nodes in parallel chunks and hashes them in order, beside
  its structure check, and keeps none of the bytes: `extract` streams the artifact, walking the
  payload again the same way. A payload of 1,024 nodes or fewer is walked once and its bytes kept
  for the print, as before. A larger one streams on every pool, one thread included: on one thread
  `nist-sp-800-53r5` peaks about 500 MiB lower, and `extract` pays for the second walk with a
  quarter to a third more time there.
- Measured again over `bbb66e8`, with this streaming, one inflate of a content stream up to 256 KiB,
  a picture's text read by unit and a table's ids mapped once: Apple M4 Pro, not a quiet machine
  (one-minute load average 3.7 as the run began, 5.6 as it ended), five interleaved rounds,
  medians, 12 threads unless said. `nist-sp-800-53r5` `extract` 1,752 → 1,731 ms and 1,434 →
  1,421 MiB peak RSS; on one thread 5,367 → 6,815 ms and 1,899 → 1,363 MiB;
  `markdown --source` 3,446 → 3,011 ms and 1,738 → 1,597 MiB. `nist-sp-800-53Ar5` `extract` 2,923 →
  2,944 ms (2,168 → 2,172 MiB) and `nist-sp-800-37r2` 683 → 676 ms (556 → 547 MiB), within noise.
  opendataloader-bench's 200 (`markdown --unstyled --source`, one at a time): p50 32.0 → 32.2 ms,
  p95 43.8 → 39.9 ms, 1.2% fewer instructions in all, one document 6.6% more (its content stream
  inflates just past the 256 KiB one-inflate cap). The measurement below, on a quieter machine
  (load 3.2 to 2.4), supersedes these numbers. `docs/measurements/memory-ceiling/` §20.
- Table planning looks for two tables in reading order that could join across a page before it maps
  pages, furniture, floors and pictures for the join, and does none of it where there are none: a
  document whose tables are all tagged skipped every join and still paid for the maps. `markdown`,
  `html` and `elements` share it.
- The parallel walk of a large payload fills its next window of canonical chunks while the writer
  hashes or writes the current one, holding four chunks a thread in all, as one window held before.
- `markdown` leaves the record and its artifact to the process's exit once every byte is written
  and flushed, instead of freeing a million nodes one by one; a failing run frees them as before.
  On Linux, `--diagnostics`' resident bytes, read after the run, now count them.
- The census counts the runs whose whitespace collapses without building each normalized string,
  and node ids are spelled with the canonical writer's digit loop rather than `format!`.
- Measured with these over `bbb66e8`, the decisions of this release included, the same way but on
  a quieter machine (one-minute load average 3.2 as the run began, 2.4 as it ended):
  `nist-sp-800-53r5` `markdown --source` 3,489 → 2,278 ms (35% less) and 1,725 → 1,573 MiB;
  `extract` 1,751 → 1,553 ms and 1,443 → 1,421 MiB; on one thread 5,271 → 6,584 ms and
  1,897 → 1,354 MiB. `nist-sp-800-53Ar5` `extract` 2,883 → 2,588 ms (2,168 → 2,147 MiB) and
  `nist-sp-800-37r2` 666 → 592 ms (555 → 552 MiB). opendataloader-bench's 200: p50 31.1 → 31.2 ms,
  p95 37.5 → 37.4 ms, 2.8% fewer instructions in all (189 documents fewer by more than 0.5%, 4
  more; the most, 6.4%, is the document past the one-inflate cap). Every output hashes the same as
  before these five changes on the 638 PDFs at one thread and at twelve, and the text of all 6,545
  benchmark documents is unchanged. `docs/measurements/memory-ceiling/` §21.
- `into_representation` takes the extract, so its runs move into the record's nodes rather than
  being copied; `to_representation` borrows as before. The CLI uses the first.
- The page fold advances the id counter instead of minting and dropping an id per run; a page's
  leading-gap slabs are counted with a prefix sum; an image drawn twice on a page is hashed once;
  a page with no bar or line chart reads no chart labels; a ruled grid's cells read only the runs
  inside the grid; layout units and page furniture are assigned page by page in parallel.
- Reading a record back (`markdown <artifact.json>`, `ground`, MCP) still checks its fingerprint on
  one thread: waking the pool there cost about 2.6 MiB a thread and saved no peak.
- `into_representation` sizes the record's node and geometry lists up front, from the extract's
  count of runs, objects and images. Grown by doubling, the copies set the peak: decision #164's 24
  more bytes a node raised it 250 MiB on `nist-sp-800-53r5`.
- Measured on this release's tree, median of 3, Apple M4 Pro, a quiet machine, 12 threads
  (`67dae19` → after): `nist-sp-800-53r5` `extract` 4,014 → 1,786 ms and 2,383 → 1,414 MiB peak
  RSS; `markdown --source` 5,662 → 3,465 ms and 2,379 → 1,701 MiB. `nist-sp-800-53Ar5` `extract`
  6.69 → 2.96 s, peak footprint 3,356 → 1,982 MiB; `nist-sp-800-37r2` 1.49 → 0.67 s, 830 → 552
  MiB. Small documents do not change: opendataloader-bench's 200 one at a time, interleaved, read
  in the same time before and after (`markdown --unstyled --source` p50 31.5 ms, p95 39 ms;
  `extract` p50 30–31 ms, p95 37 ms). `docs/measurements/memory-ceiling/` §18 and §19.
- `ethos-parser-core` depends on `rayon`, already in the lockfile through the PDF reader.

### A scan carrying a few drawn words is read beside them with `--ocr` (decision #161)

A scanner's stamp, a court filing's header, an archive's title, a printed browser header: a few
words drawn over a scanned image made the page count as text, so `--ocr` never read the scan and
nothing said so.

- Under `--ocr`, a page whose text is under 200 characters, every run of it boxed, over images
  that paint at least 40% of its visible box between them, is read as a scan is — one image, or
  several composed (decision #156); text no longer ends a composition and is not painted into it.
- The drawn runs are kept as drawn. A recognized word is written only where its box lies on the
  page and shares no area with a drawn run's box; the rest are left out and counted under the new
  limitation `recognized-words-under-drawn-text`.
- The seal moves with the reader: a recognized run is refused where its box shares area with an
  extracted run's, or has no box on a page holding extracted text. Contract §6 now reads "only
  where the deterministic reader found no drawn text"; nothing overwrites `Extracted`.
- Without `--ocr`, such a page is counted under `scanned-page-not-recognized` as `--ocr` would
  leave it (decision #132): as `ocr-not-requested` where the recognizer would read its image, and
  by the refusal's own name where it would not, such as `filter-not-decoded:CCITTFaxDecode`. The
  stderr line now reads "scanned page(s) were not read". No Markdown
  or HTML moves on any of 6,562 benchmark and private PDFs; 65 documents now report one unread
  page.
- Measured on `7bca4fe`: ParseBench-2's `--ocr` lane 57.96 → 58.52 (text 62.51 → 63.71,
  formatting 78.97 → 81.16; 57.94 → 58.50 at parse-bench 2.1.0); ParseBench's `--ocr` lane
  55.14 → 55.53 (content 77.39 → 78.97). 23 distinct pages move; one falls (−0.018, an Arabic
  scan the recognizer cannot read, now written as made-up Latin letters).
- Recognized words are never a form filler's values: #157's rule (`gutter-columns-v5`,
  unreleased) reads only the drawn runs, so a scan's words beside a drawn stamp stay where the
  recognizer placed them instead of moving beside a caption (a note from #164's review, applied
  when #161 merged).
- 14 mutations of the final code, all caught, and one more for the merge note.
- PR 58's review, before the merge:
  - The trigger counts each upright image only as far as the page's rectangular clips and form
    boxes show it, and a place two images paint only once. Adding up the placements counted a
    clipped page-size image whole, and an image under another twice.
  - A turned line, written as one run, is written beside drawn text in runs that each stay clear
    of it. Before, a line whose one box covered a drawn run lost every word.
  - The seal indexes drawn runs only on pages that hold recognized ones.
  - The review checklist (`docs/07-VERIFY-BOUNDARY.md`) now reads as contract §6 does.
  - 11 mutations, all caught.
  - Second round:
    - An image a viewer does not show counts toward no share: one drawn in a layer switched off,
      or one switched off by its own `/OC`.
    - A page of one image is read only as far as the page's clips show it; a word whose box's
      centre lies outside is counted under `recognized-words-outside-visible-box`. This holds for
      every one-image scan, not only these.
    - 6 mutations, all caught; no page these sets hold moves.
  - Third round:
    - Each word of a turned line is checked against what a viewer shows before the line is
      joined, and a word no viewer shows is dropped and counted on its own. The line's centre
      could be shown where one of its words was not.
    - The not-requested wording above is qualified.
    - 3 mutations, all caught; no page moves.
  - Fourth round: a turned line is kept whole only where its own box's centre is shown too. A
    line whose box reached past its words lost them all. 1 mutation, caught; no page moves.
  - Fifth round:
    - A turned line is kept whole only where every word's own box is clear of drawn text too. A
      word whose box reached past its line, over a drawn run the line's box was clear of, was
      written there.
    - The docs say which counter a word left out goes under: one whose box runs past the page's
      edge goes under drawn text, one whose box's centre lies outside what is shown goes outside
      the visible box.
    - The one-image limit of §14 now says what a clip and a layer bound.
    - 1 mutation, caught.
  - Sixth round:
    - A turned word joins the run before it only where its own box and the run's are clear as
      well as the two together. A word with no box a drawn run's test takes was written inside a
      clear neighbour's run.
    - The one-image limit now says the image's own `/OC` is not applied, so such an image is read;
      the round before had it read as if it were not.
    - 2 mutations, both caught.
  - Re-measured on `0ee4b4c` at parse-bench 2.1.0: ParseBench's `--ocr` lane 55.17 → 55.56
    (content 77.52 → 79.12) and ParseBench-2's 58.19 → 58.76; opendataloader-bench `--ocr` 0.8287
    → 0.8306. One page moves that did not before the review, a page of turned text whose words the
    split keeps (content 0.357 → 0.488). Without `--ocr`, no Markdown moves on 6,545 PDFs, and the
    same 65 documents report one unread page.
- Known limits (`docs/35-OCR-SCOPE.md` §15): a born-digital page on a page-size background image
  with under 200 characters is taken too; a scan's long but wrong text layer is not; a drawn run
  beside recognized lines can read differently in the projection (one drawn `8` now a
  superscript), the run itself unchanged; a clip of any other shape does not narrow an image's
  share; a turned line split beside drawn text reads in the page's order, so one read upward comes
  out last part first.

### A line's last hyphen drawn as a run of its own closes its word up (decision #160)

Where a producer draws a line's last hyphen as a run of its own — in a marked-content sequence of its
own, or untagged — the Markdown and HTML projections never rejoined the word the line broke:
opendataloader-bench `01030000000001` read `mod` / `-` / `el`, each half a block of its own. Now they
close such a word up, as they already close one whose hyphen ends the run with its letters, and the
hyphen is counted in `hyphenation-rejoin-dropped-v1` as that one is.

- The hyphen meets the letter before it on its line with no space drawn between, in its own run or
  before it, and its ink ends past the word's, so a hyphen drawn back over the word stays. The run
  after it opens the next line in lower case and passes every clause the same-run rule has: same
  page, same column, and no heading, list item, cell or page furniture on either side.
- Review fixes (CodeRabbit, PR #55): both rules now take a header or footer the reader found on an
  untagged page for page furniture, as they took one the page marks. The same-run rule had joined a
  line's last word onto the running foot below it: opendataloader-bench `01030000000017` read
  `nipart iv:`, ParseBench-2 `text_multicolumns__delays` `insurJul y 2000`. Where lists are
  inferred, an item a marker opens is no word's tail. And the tail must open the next line, not
  sit within the tolerance a skewed line keeps: ParseBench-2 `annotated__076523s007lbl_p2` sets its
  columns on baselines a few centipoints apart, and the rule had closed `dur-` onto the next
  column's `ample` (`durample`, with `transamidrug` and `erygiven` on that page). Where neither
  the hyphen's face nor the word's is measured, that tolerance is unknown and the hyphen stays.
- It stays where the word before it holds a `/`, an `@`, `www.` or a hyphen already — an address or
  a slug broken at its own characters, or a compound — or has no lower-case letter (`HWCVD-` /
  `deposited`, `X-` / `ray`), and where the run after it is struck through, underlined, bold or
  italic otherwise than the hyphen, whose marks the joined text is written in.
- Folded into `markdown-blocks-v14` and `html-blocks-v14`, which no release carries; `extract` is
  unchanged, and no rule id or profile field moves.
- Measured against `main` (`7bca4fe`): ParseBench 52.15 → 52.18, content 67.52 → 67.65 (with
  `--ocr`, 55.14 → 55.17); ParseBench-2 unchanged at 55.67, and 57.96 with `--ocr`;
  opendataloader-bench 0.8351 → 0.8349 with `--unstyled` (0.8288 → 0.8287 without), because its
  ground truth keeps most printed line-break hyphens (`infer-`), so a correct close reads as an edit.
  13 documents of the private set change, each only by hyphens closed and the bold or italic marks
  a close merges; no new refusal, crash or timeout, and the resume set is unchanged. Speed is the
  same on the gate's largest document.
- **The trade**: a compound whose next word is in lower case, broken at its own hyphen at a line end,
  closes up (`tenure-` / `eligible`, `pre-` / `existing`, a suspended `Species-` / `and`), as one
  drawn in one run already did; telling the two apart needs a dictionary, which this module's policy
  declines.

### One label heads a document nothing else heads (decision #159)

On an untagged document where no line ranks by its type and no label's style recurs (decision
#140), a paper's or a book's page with one section title set as a bold line over its prose came out
with no heading at all. Now the first label that heads a section there is a level-1 heading, where it
heads a paragraph — the text after it opens in no lower-case letter, and the next line after that
text, in reading order, sits below it no farther than it is from the label — and names no figure or
table (`Figure 3.3.`, `TABLE I.`, `Figure S1`, `Table A.2`, `Algorithm 1`, `Abbildung 3:`).

- Folded into `type-size-v8`, which no release carries; the heading limitation's wording says so.
- Measured over `b3030f8`: opendataloader-bench headings (MHS) 0.6372 → 0.7006, overall 0.8126 →
  0.8288, 8 documents up, none down, no false heading on a document whose ground truth has none;
  with decision #158's `--unstyled`, 0.8351. ParseBench and ParseBench-2, with `--ocr` and without:
  no page down, formatting up a little. The heading bounds' eleven documents, the gate's documents,
  the private set and its resume set unchanged.
- **The trade** (`docs/measurements/headings/README.md` §17): nothing in the type tells one label
  over text from a form's `Total`, an invoice's `Bill To` or a resume's `EXPERIENCE` alone over
  theirs, so 10 of the 40 made-up probes decision #140 kept clean now gain a `#` line.
- A second review, before the merge: the paragraph test compared signed distances, so a raised mark
  on the text's own line (cents, a footnote mark), or the next column's top, passed as the line
  below, and a label over a value (`Total` over `1,234.00`) became `#`; and the caption test read
  only a caption word and a digit, missing Roman numerals, letter labels, `Figure:`, `Scheme`,
  `Algorithm` and other languages' words, and a caption drawn a word to a run. Both fixed, with
  tests; one letter is read as a Roman numeral only as `I`, `V` or `X`, and never after `Exhibit`,
  so `EXHIBIT C` still heads its attachment. Re-measured: opendataloader-bench 0.8288 (0.8351 with
  `--unstyled`) and ParseBench formatting 51.40 as before; the made-up probes are the same ten.

### Markdown and HTML without the marks for a run's style, on request (decision #158)

`markdown --unstyled` and `html --unstyled` write every run's text without the marks for its style:
no `**`, `*`, `~~`, `<u>`, `<sup>` or `<sub>`, no `<strong>`, `<em>`, `<s>` in HTML. The text,
headings, lists and tables are as without the flag, and every `source` segment of the anchor map is
the one the default writes, so a quote binds as before; only `syntax` bytes go.

- For a reader that compares text and has no use for its look. opendataloader-bench's reading
  order compares the Markdown's raw characters with a ground truth that writes no emphasis, and its
  adapter now asks for the flag: NID 0.8912 → 0.8988, overall 0.8288 → 0.8351, 7th of 13, above
  opendataloader (0.831). ParseBench scores bold and strikeout, and its adapter does not ask.
- Counted as `inline-styles-not-written-v1` in the structural census, once per run a mark would
  have marked; without the flag the artifact is the default's, byte for byte. Off by default; no
  rule id moves. MCP and the SDKs do not offer it.
- A second review, before the merge: the first build wrote no emphasis at all, so a bold run and the
  plain run after it in one marked-content sequence ran into one `source` segment naming both, and a
  quote of the bold words no longer bound to its run (7 of the 8 gate documents). The spans now open
  and close as they would with their marks unwritten, each segment cut where a mark would stand, and
  a rule reading the text before a span (GFM's for a strikeout) reads the styled text's last
  character, so every segment is the default's; the count no longer counts runs left out or in a
  table cell. Known limit: Markdown escapes no block syntax in a run's text, so a styled run opening
  a line with `#`, `>`, `-` or `1.` reads as block syntax without its marks, as a plain run does.

### A form filler's values are read beside their captions (decision #157)

A tool that fills a PDF form appends its values to the end of the page's content stream, each
in a font of its own. Reading order keeps content-stream order inside a block of text, so every
value came out after all the captions of its block, or at the foot of the page, and a reader
could not tell which value answered which caption.

- The longest last stretch of a page's runs whose fonts no earlier run uses is a filler's overlay
  where at least three of its runs, and at least half, lie among the page's own baselines, none
  holds more than eight words, and it brings a font of its own for at least one run in three. Each
  of its runs is read after the caption on its row (one ending before it, or whose own leader
  runs under it, `Name: ____`), else after the line above it; a one-glyph mark (`✓`, `X`, a
  ZapfDingbats `4`) beside the option it ticks. Values in a table, in another column, drawn over
  the page's own words, set more than three times larger than their caption (by the height of
  its measured box, not its `Tf` operand), or marked `/Artifact` by the page — a watermark turned
  on it, which no box measures — stay where they were, and an overlay as much drawn over words as
  read beside them, or more, moves nothing.
- Folded into `gutter-columns-v5`, which no release carries; no rule id or profile moves.
- Measured: ParseBench-2 55.25 → 55.71 (forms 67.39 → 70.14), with `--ocr` 57.54 → 58.00 (54th
  → 53rd of 57); ParseBench, opendataloader-bench, the private set's 250 runs and its resume set
  unchanged, with `--ocr` and without.
  Measured on all 4,317 ParseBench-2 pages, the font share keeps the rule to forms: without it the
  stretch qualified on 265 pages that are no form, a fifth of the chart pages; with it on none.
- Reviewed with made-up PDFs: the first build paired values with the row above when a caption's
  leader ran under them, read a ZapfDingbats tick as the option before it, spliced watermark tiles
  and stamps into paragraphs, and missed the font share. Fixed, each with a test; 21
  mutations of the final rule, all caught.
- A second review, before the merge: text drawn last beside lines of prose — a pull quote, a
  figure's labels in a form XObject — was read into the paragraph beside it. A value is now read
  after the nearest run on its row only where that run is a caption: it ends in a colon, a question
  mark or a leader, it is one glyph other than a bullet (a box, `£`, a form's `×`), or it ends a
  phrase of at most five words (a leader no word) that ends no sentence, the phrase its line's runs
  set less than their size apart; otherwise the value stays where it was, never read after a caption
  farther off. A one-letter or one-digit value was held to a check mark's 60 pt reach and left at
  the page's foot, and a comb field torn; it now reaches as any value does. A line followed into a
  table put a value after the table's first row; it stops at the table. An overlay of more than
  1,000 runs moves nothing (a crafted page of 64,000 runs took 27 s), and each line's phrases are
  read once for the page. Each with a test. Re-measured: ParseBench-2 forms 70.14 → 69.86 (2.1.0:
  69.72), overall 55.71 → 55.67 and with `--ocr` 58.01 → 57.96 — values beside a caption of more
  than five words with no colon now stay where they were; nothing else moved anywhere.
- Known limits (`crates/ethos-parser-pdf/src/drawn_last.rs`): a filler that draws every value in
  one font, a form whose title alone has a font of its own, a value set over its caption, a
  sidebar drawn last closer than the column gutter, a page that draws its own words in fragments
  each in a font of its own; a value set under its caption, on a row another caption ends on, is
  read after that one; a wrapped value's second line is read after the line above it; and a
  caption of more than five words ending in no colon, question mark or leader reads as prose, so
  its value stays where it was.

### A scan stored as several images is read with `--ocr` (decision #156)

A scanner often stores a page as a background image and the one-bit masks its text is stencilled
with, or as strips. `--ocr` read a scanned page only where it painted exactly one image, so such a
page was refused `several-images` and gave no text.

- The engine now keeps what a scanned page painted, in paint order — each image, and each single
  rectangle filled in a known colour, as much of each as a rectangular clip and every form's
  `/BBox` show — and the recognizer composes it on white into one raster and reads it. A
  stencil paints its fill colour; a soft mask that is a gray image without `/Matte` weighs its
  image over what lies beneath; content in a layer switched off is not painted.
- A page that paints anything a composition does not hold is refused by name,
  `several-images:<what>`: `stroke`, `path-not-rectangular`, `shading`, `inline-image`,
  `clip-not-rectangular` (a clip of another shape, or a form box its matrix turns),
  `graphics-state-not-read` (a blend mode, soft mask, fill alpha or transfer function),
  `layer-not-read`, `fill-colour-not-read` (a space whose components do not read as gray, RGB or
  CMYK, or another number of operands than it has), `annotation` (one a viewer draws over the
  page). With `--ocr` the page counts under `scanned-page-not-recognized`; without it, a page the
  trigger refuses so is not counted (`docs/35-OCR-SCOPE.md` §7).
- The raster lies over the visible box at the finest image's density, at most 300 dpi and 40
  megapixels. Each image is sent once; a page that paints more than 400 million pixels between its
  paints, or holds more than 65,536 of them, is refused `composite-too-large`.
- `ethos-parser-ocr` takes a new request kind, `composite` (`ocr/src/compose.rs`): integer
  maths, the nearest sample at each pixel's centre, every CPU the same bytes. Its identity and the
  rule id `ppocrv5-mobile-v1` do not move; no release carries either.
- Measured: ParseBench-2's `--ocr` lane 57.18 → 57.54 (text 61.74 → 62.51, formatting 77.57 →
  78.93; nine of the census's eleven pages read, two refused as `JBIG2Decode` and
  `CCITTFaxDecode`); ParseBench's `--ocr` lane 54.69 → 55.14 (content 75.48 → 77.39), no page
  down. Without `--ocr` nothing moves on ParseBench, ParseBench-2, opendataloader-bench or the
  private real-document set.
- Reviewed with made-up PDFs before it was measured: the first build read text a viewer hides
  through an image's own `/OC`, a transfer function, a turned form box, a stencil's soft mask, four
  operands in an RGB space and an annotation over the page, and sent an image once per paint.
  Fixed, each with a test; 29 mutations of the final code, all caught.
- A second review, before the merge: an annotation with no appearance that a viewer still draws from
  its own entries (a `/Square` or `/FreeText` filled white) hid text the composition read; one of a
  kind a viewer fills or strokes so — a square, a circle, a polygon or polyline, a line, ink, free
  text, a stamp, a redaction — now refuses the page, while a link, a note, a highlight or a field
  with no appearance draws nothing over the text and does not. Four points doubling back on an edge
  name two `x`s and two `y`s and enclose nothing; such a path was filled and clipped as a whole
  rectangle, reading text a viewer hides and losing text it shows, and is now refused; a point named
  twice at once is one point, so a rectangle drawn so still composes. The recognizer decodes every
  image whole, so a few kilobytes of large masks took gigabytes; a page's images may now hold 64
  million pixels between them, checked by the engine and the recognizer. `/DeviceRGB cs` with no
  colour set paints the space's initial black, and a `/ColorSpace` entry naming a device space
  outright reads as one; both were refused. Each with a test. Re-measured: ParseBench's and
  ParseBench-2's `--ocr` lanes read as before on every page (55.14; text 62.51), and so does every
  other lane.
- Known limits: a page of one image keeps its path, so a fill or annotation over a single scanned
  image is still not read, and the image's own `/OC` is not applied: a single image it switches off
  is read (`docs/35-OCR-SCOPE.md` §14;
  since #161's review, a rectangular clip and a layer switched off around the image bound what is
  read); optional content's `/AS`
  auto-state is not applied, so a layer a viewer turns on by it stays off.
- The two readings the review added are shared with `--drop-hidden` (decision #139): a graphics
  state with a transfer function, and a form box its matrix turns, now leave what is painted under
  them uncompared with a run's colour there, as a blend mode and a clip of another shape already
  did.

### cargo-deny checks the recognizer's dependencies

`ethos-parser-ocr`, which every release archive carries, builds in its own workspace (`ocr/`) with
its own lockfile, and the root's `cargo deny check` never saw those crates. A review on 2026-11-18
found every one permissively licensed, but nothing kept it so.

- `ocr/deny.toml` applies the root's policy to that workspace: a licence allowlist of Apache-2.0,
  MIT and Unicode-3.0 (each one the graph needs, measured with `cargo deny list`), the root's
  network bans copied whole, and crates.io as the only source.
- `cargo deny --manifest-path ocr/Cargo.toml check` runs in `ci/gate.sh`'s `deny` step and as CI's
  `deny ocr` step.
- CI's `deny rejects AGPL` job flips `ocr/Cargo.toml` to AGPL-3.0 as well and requires cargo-deny
  to refuse it, by exit code 4 and by the crate's name.
- The README's licence notes name the recognizer beside the engine and the assist binary.

### An install script, a sample page, and a README that starts with trying it

- `install.sh` installs a release on macOS or Linux in one line: it picks this machine's archive,
  checks it against the release's `SHA256SUMS.txt` and that its engine starts, and copies the
  binaries into `~/.local/bin` (`ETHOS_PARSER_VERSION`, `ETHOS_PARSER_INSTALL_DIR` and
  `ETHOS_PARSER_RELEASE_URL` change that). Nothing is installed if either check fails, nor where
  a copy fails (review): every binary is copied beside its target before any is renamed over
  one. It is fetched from the repository, so the release assets are unchanged.
- `docs/sample.pdf`, a made-up one-page report with a ruled table, an image and one line drawn
  invisible, for the quick start.
- The README leads with what the parser is for, the one-line install and three commands on the
  sample, then one install line per kind of user, tested: the CLI, Claude Code's MCP, Python 3.10+
  from a git subdirectory, and Node 18+ from a shallow clone.
- The ranked benchmark tables move to `docs/BENCHMARKS.md`, re-measured on `caf1b7c` and placed on
  the leaderboards as they are scored today: ParseBench, re-scored by its maintainers on 15–17
  November, 52.33 for the engine (113th of 158), 55.77 with `--ocr` (106th), 65.34 with the assist
  model as written (on `0f6c8a3`); ParseBench-2, new here, 56.07 for the engine (54th of 57) and
  59.00 with `--ocr` (53rd); opendataloader-bench 0.837 (6th of 13). The long install notes move to
  `docs/INSTALL.md`.

### A page drawn turned is read upright (decision #155)

A page can set all its text a quarter or half turn round with no `/Rotate` declaring it — a
landscape table on a portrait page, a page placed upside down. The engine laid it out as declared,
so its lines ran down the page and its tables and reading order fell apart.

- Where nine tenths or more of a page's characters, and 40 or more, on four lines or more, travel
  one way other than the one the declared rotation stands upright, the page is read in that way's
  upright frame: runs, rules, images, tables, figures and reading order alike. A run that does not
  move, runs off the axes (a diagonal watermark) or is mirrored counts against every way; a stamp
  down the margin is too few lines, and a run of spaces inks no line (review). A line is level
  or upright as the page is read (review): on a page read a quarter turn round, a line drawn up
  the declared page is a level rule. The page record states `turn` (90, 180 or 270, quarter
  turns clockwise beyond `rotation`), its `width`, `height` and `visible` are the turned page's,
  and `PageRecord::to_declared` maps a box back, `None` for one past the page's edge (review).
  Under `page-observations-v5`, which no release carries yet.
- A running head or folio set upright on a turned page is still furniture; a table joins across
  pages read in the same frame; the overlay draws where the text is; `elements` carries `turn`;
  `ground`, whose page has no `turn`, states the frame as its `rotation`. `--assist` answers a
  turned page at the size the renderer draws it and turns the model's boxes onto the record's
  frame.
- Measured: ParseBench-2's engine lane 53.46 → 53.91 (tables 47.27 → 49.98, its tables subset
  57.33 → 62.69); ParseBench's `--ocr` lane, opendataloader-bench and the private real-document set
  unchanged.
- Known limits: a page that mixes ways (a turned table under an upright running head and foot
  can fall short of nine tenths) is read as declared; invisible text counts, so a scan's text
  layer drawn turned turns its page; a scan `--ocr` stands upright (decision #153) is recorded as
  declared; PDF only.

### Strikeout and underline, from the lines a page draws (decision #154)

A PDF has no strikeout or underline: a word processor draws a thin line through or under the
words, and the engine wrote them plain, so a redline's deletions read as text still in force.

- A run is `strikeout` or `underline` in the record where a thin, level line drawn solid runs
  through its middle (0.15 to 0.5 em above the baseline) or just under it (to 0.3 em below), over
  three quarters of the run, with no stretch of the line longer than an em marking no run and no
  vertical line ending at its ends. A table's rule, a running head's rule, a box, a thick stroke
  painting a background, a dashed guide and a white or unstroked line mark nothing, outlined as
  a rectangle too (review); a superscript
  or subscript is never struck. Under `page-observations-v5`, which no release carries yet.
- Markdown writes `~~` and `<u>`, HTML `<s>` and `<u>`, in headings too but never in a table
  cell; a space between two marked runs keeps the span whole, and a strikeout stays open where
  only the emphasis inside it changes. A run holding a `~`, or set against one, is not written
  struck in Markdown, nor one whose `~~` would open between a letter or digit and punctuation,
  which GFM reads as text (review).
- Measured: ParseBench-2's engine lane 51.97 → 53.46 (strikeout 14.1 → 76.8, underline 20.0 →
  89.2); ParseBench's `--ocr` lane 54.67 → 54.68; opendataloader-bench's NID 0.8922 → 0.8911 and
  MHS 0.6378 → 0.6372, its scorer reading `<u>` as text — the owner kept underline on by default.
- Known limits: a run is the grain (a line through part of a run marks none of it); rotated text
  is read as if level; PDF only.

### A page scanned on its side or upside down is read upright (decision #153)

`--ocr` read a page fed to the scanner sideways or upside down as it stood, which is mostly
nonsense. `ethos-parser-ocr` now holds a fourth model, PaddleOCR's page-orientation classifier
PP-LCNet_x1_0_doc_ori (Apache-2.0; source and SHA-256 in `ocr/models/MODELS.md`), stands each
page upright before reading it, and maps every box back to the page as stored.

- A page is turned only where every view agrees: the model's centre square and the whole page,
  each turned 0 to 3 quarters more, read the same turn. Taken alone, its top label turned four
  upright ParseBench pages (a chart, a folded letter, handwriting, Japanese). Labels only; no score
  is kept.
- The recognizer's identity gains `ori_sha256`, pinned by the engine (profile draft schema
  updated); an engine and a recognizer from either side of this change refuse each other.
- The declared limitation `recognized-text-orientation-not-corrected` now says what is and is not
  turned: text turned against the rest of its page is not; a body turned under an upright header
  turns the page, its header then read sideways.
- Measured: ParseBench's `--ocr` lane 54.66 → 54.67, one page up, none down; the private
  real-document set and its resumes unchanged. Known limits (`docs/35-OCR-SCOPE.md` §13): a turned
  page keeps its own frame, so its tables are not read.

### A scanned form's fields read as a table (decision #152)

On a page read with `--ocr`, a form's labels and values — `Invoice No:` beside its number — came
out as every label, then every value: the recognizer reads two columns down each, and decision #125
takes its order as no evidence, so a recognized grid of two columns never stood as a table.

- `whitespace-tracks` now reads one as a table where every label holds one colon and ends in it, no
  two labels alike, beside values that are no running text and hold no word ending in a colon. A
  blank form's two columns of labels, labels beside a column of prose and a transcript naming its
  speakers again stay columns (review). Values rising like page numbers are no table of
  contents (review). A form has no header row: a line just above its fields is none of them.
- Folded into `whitespace-tracks-v16`, which no release carries yet; no `profile_sha256` moves.
  Measured: a made-up invoice scanned three ways reads as its drawn copy's table; ParseBench
  (`--ocr` too), opendataloader-bench and the private real-document set unchanged on every page.
- Known limits: all or nothing. A short line on the labels' track just under the last field, or a
  label with no value between two fields, folds into a label and the form stays columns; a field
  named twice, values a third or more of which open lower-case, a full-width colon and a colon
  misread as `;` are not read as fields.

### A table's header row the next page repeats is left out of the joined table (decision #151)

Where a table goes on onto the next page under a repeat of its header (decision #142, below),
Markdown and HTML wrote that repeat as a row of the joined table, so a grid read from them held a
row of column names between two rows of values. **The representation is unchanged**: it keeps the
row, as it keeps both tables.

- By default the repeat is left out, counted under the census bucket
  `repeated-table-header-not-projected-v1`. `markdown --keep-repeated-header` and
  `html --keep-repeated-header` (`ProjectionOptions::keep_repeated_header`) keep it a row; the
  flag wins over `--drop-furniture`, which no longer decides it. The MCP `markdown` tool writes
  the default, the row left out and counted in its summary.
- Only a first row that repeats the header cell for cell, every cell one row tall, goes, as
  before; a header two rows deep joins and stays a row. The element view is unchanged: it gives
  the record's cells, every row with its page.
- A drafting model's page (decision #147) is swapped as before: the swap test counts the
  repeated header among the words the engine read, kept or not. A model table is a duplicate where
  it equals the joined table as the projection writes it, so one equal to a table whose only
  continuation row was the repeat is now a duplicate (review).
- Folded into `markdown-blocks-v14` and `html-blocks-v14`, which no release carries yet; no
  `profile_sha256` moves. Measured: ParseBench and opendataloader-bench byte-identical (every
  document one page but one of three, with no join); on the gate's eight PDFs with their structure
  trees stripped, three change, 28 joins each losing one row and nothing else, and
  `--keep-repeated-header` gives the earlier bytes on all eight.

### `--assist-pages`: a trigger chooses the pages a model reads (decision #150)

`extract --assist` asks for a page only where the engine's own record says a model could help. The
signals are read from the sealed engine-only record before anything is asked, by
`ethos_parser_core::assist_trigger`, new and public:
- **S1, a scan:** the page's `scanned-page-not-recognized`, or a recognized run on it.
- **S2, few words:** under 20 distinct words in its runs, joined in order, since the engine splits
  a word it kerns across runs; a run on another baseline opens a new line after a space, so the
  last word of one line and the first of the next never fuse (review).
- **S3, a figure** region on it, a table read from it or not; **S4, a table** on it.
- **S5, a picture:** an image painted over a quarter of the page's visible box or more, clipped to
  that box.
- **S6:** a run holding U+FFFD.

`--assist-pages trigger` is the default; `all` asks for every page the record lists, and a LIST
(`1,3,7`, digits only, so `+1` is refused) for those pages, sorted and made unique. A page the
record does not list, as one `--max-pages` cut, is never asked, and stderr counts it
(`assist-pages-left-out`); a page past the document's end is the assist binary's to refuse. The
nodes are grouped by page in one pass: on the gate's 733-page `nist-sp-800-53Ar5`, `extract
--assist` with nothing asked takes 7.2 s, as plain `extract` does, where a scan of every node per
page took 73.6 s (review). Engine-only output does not move (gate sample, 54 of 54 outputs byte-identical).
- **Measured** on ParseBench, over the PDFs of decision #123's lane read with `extract --ocr` (2,023
  of 2,036; the engine refuses 13): the trigger sends 1,694 of the 2,023 pages (83.7%; 77.6% of the
  2,511 PDF examples), and 823 of the 869 examples #123's lane scored above the engine-only lane
  (94.7%; 92.4% weighted by the score gained): tables 285 of 298, charts 419 of 443, content 72 of
  77, formatting 47 of 51. The 42 PDFs it misses are charts and tables the engine read as neither a
  figure nor a table, beside pictures under a quarter of the page. `trigger` stays the default, its
  recall over 90%. The line rule moves no page sent.
- Tested: one record of eleven made-up pages, each signal alone and three near misses, every signal
  and boundary mutation-checked; the CLI's page lists, the budget's pages and `+1` through the fake
  assist binary.

### `extract --assist` asks a model server through the assist binary (decision #149)

The fourth step of the assist lane. `ethos-parser extract doc.pdf --assist SERVER --assist-answers
FILE [--assist-model ID@VERSION]` runs `ethos-parser-assist ask SERVER FILE PAGES [MODEL] <PDF`,
then reads FILE back exactly as `--assist-answers FILE` does. So the output is a function of the
PDF and FILE: a later `--assist-answers FILE` gives the same bytes, and a stopped run resumes.
**The engine gains no network code and no renderer**, and engine-only output does not move (gate sample, byte-identical). A live run on this Mac against LightOnOCR-3-0.8B on MLX: `check` ready in 8.7 s, and `extract --assist` on a made-up two-page PDF asked one page and gave the bytes `--assist-answers FILE` gives.
- **Found** as `--ocr` finds the recognizer: `ETHOS_PARSER_ASSIST`, or `ethos-parser-assist`
  beside `ethos-parser`, refused by name when missing. Its `identity` must state the renderer and
  request this build reads, or it is refused before any page is asked. The two binaries share one
  discovery function, which now makes a relative name absolute against the working directory,
  where it was checked (review): a bare name was checked there and then run from `PATH`, so a
  binary planted on `PATH` ran. **This fixes `ETHOS_PARSER_OCR` too**, which had the flaw since
  decision #120.
- **Spawned** with the PDF on stdin and SERVER, FILE, the pages and the model in argv. The key,
  `ETHOS_PARSER_ASSIST_KEY`, reaches it only in the environment it inherits; the engine never reads
  it. The child's stderr is passed on line by line from a thread of its own while the PDF is
  written, lossily where it is not UTF-8 (review: a child that spoke 200 KB before reading
  deadlocked `extract`, and a line that was not UTF-8 closed the pipe and killed the child). No
  timeout is set: each request is bounded by curl's, and a child that hangs otherwise hangs
  `extract`, as a hung recognizer hangs `--ocr`.
- **Exits, by name:** 3 (a page not rendered) reads FILE as it stands and says
  `assist-page-not-rendered`; 4 is `assist-server-unreachable`; 5 is the child's refusal as
  `assist-` and its name (`assist-curl-not-found`, `assist-model-not-chosen`, ...), or the
  `assist-answers-*` name the merge gives; any other exit is refused with the child's last line.
  Each refusal exits 2 with nothing on stdout.
- **Nothing to ask** (no page chosen, or none drawn) and no FILE gives the engine's record alone,
  said on stderr (`assist-nothing-attached`). **A FILE reused from an earlier run keeps its pages**,
  which are attached with the new ones; only a page with no reply is asked.
- **A version left out is not compared**, on either path (review): `ethos-parser-assist ask` with
  a MODEL of no `@VERSION` now resumes a FILE recorded under a version, and keeps it, as the merge
  under `--assist-model ID` already did; another version named is still refused. A FILE of error
  pages only holds no reply to keep: it takes the model named, and its version (review: it kept
  the version it was first asked under).
- Tested: six CLI tests against `tests/fake-assist.sh` (argv, stdin, the key, every exit, a
  missing binary, another renderer or request, a bare name beside a planted one for both binaries,
  200 KB of stderr before a 200 KB PDF is read, a line not UTF-8), one resume test of the assist
  binary, and one end-to-end test in `assist/tests/` that runs both
  binaries against a fake server on 127.0.0.1: the key in a header only, the bytes
  `--assist-answers FILE` gives, a resumed run asking nothing, an unreachable server refused by
  name. Each guard was mutation-checked. `assist/tests/` now needs the engine built
  (`target/debug/ethos-parser`, or `ETHOS_PARSER_BIN`), which the gate and CI build first.
- **Run live** on an M4 Pro against LightOnOCR-3-0.8B under mlx-vlm on 127.0.0.1: `check` ready in
  8.7 s, and `extract --assist` on a made-up 2-page PDF asked the 1 page the trigger chose in 8.5 s,
  9.2 s end to end, its bytes those `--assist-answers FILE` gives.
- `assist/README.md` and `docs/37-ASSIST-TRANSPORT.md` §7 give the recipe: `ethos-parser extract
  doc.pdf --assist http://127.0.0.1:8089 --assist-model ID@VERSION --assist-answers
  doc.answers.json`.

### Every release archive carries the assist binary, and no model file (decision #148)

The owner's call (2026-11-15): `ethos-parser-assist` ships in every release, beside
`ethos-parser-ocr`, and no model file goes in the repository or a release. **The engine is
unchanged**: no root crate, lockfile or output moves (a local dry run on aarch64-apple-darwin built and verified the six-file archive).

- `ci/release-artifacts.sh` builds the assist binary in `assist/` on its own pinned toolchain
  (1.98.0) for Linux, Windows and both macOS architectures, and packages it beside the engine. Its
  `identity` line is one more fingerprint row every runner must print alike; its `render` pixels
  are not compared, being unmeasured on other CPUs.
- **No model file ships.** An archive must hold exactly the three binaries, `LICENSE`, `NOTICE` and
  `README.md`, or the script fails that target. A run whose native target produced no archive, a
  binary missing after its build, fails (review: it went on and could exit 0). A test fails on a tracked model file
  (`.onnx`, `.safetensors`, `.gguf`, `.npz`, `.mlx`, `.pt`, `.pth`, `.ckpt`) outside the
  recognizer's `ocr/models/`, or a `.bin` over 1 MiB.
- `NOTICE` gains the assist binary's section: hayro's built-in fonts (PDFium, BSD-3-Clause) and
  Adobe CMaps (BSD-3-Clause), the notices its BSD-3-Clause, MIT and Unicode-3.0 crates ask for, and
  every crate `assist/Cargo.lock` locks with its licence, which a unit test holds to the lockfile.
- On Windows the binary ships, and `ask` and `check` are refused `curl-not-run`, since the page
  reaches `curl` through `/dev/fd`; `render` and `identity` work. README, `assist/README.md` and
  `docs/RELEASING.md`'s release notes say so.
- Measured on this Mac (`--target aarch64-apple-darwin`): `verified`, 36 fingerprint rows, and an
  archive of the six files, the assist binary 6.9 MB. The workflow has not run with it yet.

### A drafting model's blocks reach Markdown and HTML, labelled `Proposed` (decision #147)

The third step of the assist lane: `markdown` and `html` read the record's `assist` key, place the
model's blocks by the rule the pin names (`assist-lightonocr-v1`, decision #123's lane with three
changes) and say what they wrote and left out. **Engine-only output does not move**: without
`--assist-answers` every `extract`, Markdown and HTML byte is what it was.

- **A page the engine read under 30% of the model's words of is the model's page.** In decision
  #123's words (distinct runs of letters, digits and `_`, two characters or more, lower-cased, tags
  removed) and in integers: `10 * shared < 3 * model` and `2 * model >= engine`, `model` counting
  the words of the blocks a swap would write — not a reply's cut last block, not furniture
  `--drop-furniture` leaves out, not a table's text outside its cells, not a line the guard leaves
  out (review: thirty blocks each with a contradicted value swapped a page for words it did not
  show), so no page is swapped for words it would not show, nor to nothing — and `engine` the
  page's share of the engine-only Markdown, a table's repeated header kept (decision #151). The engine's runs and tables there are left out, counted in `coverage.dropped` under
  `replaced-by-proposed-page-v1`, and the census balances; a table the next page goes on with is
  not joined across such a page (decision #142's join held off), so no row is written that no cell
  holds. Where the page's first node stood, the model's blocks follow in reply order.
- **Every other page gains the model's tables and charts at their reading position**: each with the
  `title` or `caption` just before it, unless every word of that is the engine's on the page
  (a line the guard leaves out not counted, review),
  after the last run of the page, in reading order, that overlaps it across and starts above its
  foot, at the next block boundary (never inside a paragraph, a list or a table), or before the
  page's first node where no run does. Every other block stays in the record, counted.
- **Model text is labelled, and cannot leave its label.** Each insertion — a swapped page, or a
  table or chart with its caption — is one Markdown block quote: first `> **Proposed:** WHAT by
  ID@VERSION; model text, not read from the document.` (WHAT `page N as read`, `table`, `chart`,
  or `chart values estimated` where the guard marked a value an estimate; on a swapped page
  `page N as read, chart values estimated`, since its Markdown table writes no cell's mark (review)), last `> **End of
  proposed text.**`, and between them the model's blocks one quote deeper, every line opening
  with `> >`, the model's blank lines too, so no model text stands where the label or the end line
  stands, whatever it writes. The model's text reaches it only through one escape: references
  decoded and U+0000 left out (a `&#0;` too) before anything is measured, then `&` and `<` written
  as `&amp;` and `&lt;`, so no HTML block, comment, tag or autolink forms (a tag a removed one
  rebuilt included); every `[` and `]` after a `\` (a `\` before one doubled), so no link, image
  or link reference definition forms; the first of a run of three backticks or tildes where a
  fence could open after a `\`; a `\r` a line break, so no line stands outside the quote; code
  inside a fence longer than any run of backticks in it as written, the model's own fence taken
  off. In HTML each insertion is one `<blockquote class="ethos-proposed"
  data-derivation="proposed" data-model="ID" data-model-version="VERSION">`, the label a `<p>`
  first and `<p><strong>End of proposed text.</strong></p>` last, the model's blocks between in a
  `<blockquote>` of their own, so a browser indents them with no style sheet; its text escaped.
  The model's id and version are escaped as its text is, in both.
- **An exact duplicate is left out**: a model table whose rows, cells (whitespace collapsed) and
  spans equal those of an engine table it overlaps on half the smaller box or more; otherwise both
  stand, the engine's first.
- **The guard's marks decide what is shown** (decision #146): `contradicted` and `unsupported`
  lines are left out and counted, a table cell emptied, never removed (in HTML
  `data-dropped="contradicted"` or `"unsupported"`); `disputed`, unchecked and bound lines are
  kept; a chart's estimates are kept and labelled (`data-estimate="true"` on the cell); a reply's
  cut last block, truncated or a loop, is left out. Under `--drop-furniture`, a swapped page's
  `header`, `footer`, `page_number`, `header_image` and `footer_image` blocks go too.
- **Model HTML never passes through.** A table is read into its cells and written by this engine:
  a GFM grid in Markdown, its spans flattened and counted, and a `<table>` keeping its spans and
  header cells in HTML; a `table` block holding no cell is left out, as is one whose spans would lay
  it out on more than 100,000 slots, both counted `proposed-table-unparsed-v1` (review: rows each
  starting past the spans above asked gigabytes; ParseBench's largest table lays out on 3,326). In any text, tags other than
  `<sub>`, `<sup>` and `<br>` are removed (an inline one with nothing in its place, any other with
  a space) and those three written by this engine, balanced, a space between two of them kept
  (review). A character reference is decoded,
  `&dollar;` too, then escaped. A title keeps the model's own `#` level, or is level 1; a formula
  loses one outer `$$` or `$` and is fenced in `$$`; code is fenced; as ParseBench's
  `_render_block` writes them, but for the language guess on code, which is not ported.
- **The anchor map gains a third kind, `proposed`**, naming the one `m`-numbered block its bytes
  came from: never invertible, as `syntax` is not. The labels are `syntax`. Breaking for a library
  caller matching `SegmentKind` exhaustively.
- **The census**: `MarkdownArtifact` and `HtmlArtifact` gain `proposed`, present exactly where the
  record holds an `assist` key: the rule, the model, and a line per page asked — its model,
  engine and shared word counts, whether it was swapped, how many blocks were written, and what
  was left out by code (`proposed-table-duplicate-v1`, `proposed-value-contradicted-v1`,
  `proposed-line-unsupported-v1`, `proposed-block-truncated-v1`, `proposed-table-unparsed-v1`,
  `proposed-block-not-projected-v1`; in Markdown, `gfm-span-slots-unrepresentable-v1` for a model
  table's spans). MCP's `markdown` summary says how many of the model's blocks the artifact
  writes, and on how many pages its reading replaced the engine's. `markdown --help` and
  `html --help` say what an assisted record projects to.
- Library: the `proposed` module, `ProposedCensus`, `ProposedPage`, the seven codes and
  `SegmentKind::Proposed`. Draft schemas: the `proposed` segment kind and census on both
  projections, and `replaced-by-proposed-page-v1`.
- Not ported: ParseBench's `_repair_dollar_delimiters`. Measured on decision #123's replies, it
  changes 8 blocks on 3 pages, none of which this rule projects (text, list and footnote blocks on
  pages not swapped), so it is worth nothing here.
- Measured on decision #123's replies to the 1,567 ParseBench pages the engine reads, attached as
  decisions #145 and #146 attach them (`extract --ocr --assist-answers`): the swap test picks 88
  pages, and decision #123's Python lane, on the same engine's Markdown, 86 — the 86 its stored run
  swapped. The two others, a Marathi and a Telugu page, are combining marks, which Rust's
  `char::is_alphanumeric` keeps inside a word and Python's `\w` does not. Counting only the words
  a swap would write changes `model` on 222 pages (27 a cut last block, 195 a table's text outside
  its cells) and moves no decision. Markdown and HTML swap the same pages, and two runs give the
  same bytes on all 1,567.
  Engine-only `extract`, Markdown and HTML byte-identical to decision #146's build on the gate's 113
  documents and opendataloader-bench's 200. ParseBench, with LightOnOCR-3-0.8B on hayro pages through the product lane: 71.91 overall where the benchmark adapter unwraps the quote markup (its converter reads no table or title inside a quote; written as is, 65.33); 71.07 was the bar. The guard costs 0.10 of it.

### A guard checks a drafting model's blocks against the engine's runs, in the record (decision #146)

The second step of the assist lane: each block a model proposes is checked against what the engine
read inside its box, and what the page contradicts is marked to be dropped. **Engine-only output
does not move**: without `--assist-answers` every `extract`, Markdown and HTML byte is what it was,
and so is every profile's hash.

- Each block with a box carries a `guard`: the distinct words of the engine's legible text runs
  whose box centre lies in the block's box (the grid mapped onto the visible box, widened by 10
  grid units), the share of the block's words among them in thousandths (reported, never a gate),
  its line count, how many lines bind, and the lines flagged, each with its first value not found.
  A run holding U+FFFD, or one the engine found hidden, invisible, off the page or too small, is no
  evidence. The runs are joined as `ground` joins them into elements, with no table claiming its
  cells, then read line by line: a page the engine reads glyph by glyph keeps its words, two lines
  are never glued, runs more than a quarter of their height apart on either side are two pieces
  (half, after a space the engine read: a page letter-spacing digits sets one between them, and
  `19 ,5 2 1` held no `19,521`),
  two pieces are never one value, nor two lines but where the first ends in `. , : / -` (a range or
  a link the page wraps, `2007-` above `2023`; review: `12` above `34` held `1234`), and a printed
  `<` and `>` hide nothing between them.
- A block's lines are a table's or chart's cells, row by row, and the text outside them (a caption,
  words after the table), or else its text's lines; blank lines outside a cell do not count.
- A value is decision #123's prototype token with any script's decimal digit: a run of ASCII
  letters and digits holding a digit, going on through `. , : / -` (`1,234.5`, `2024-03-01`),
  compared as written, but that a dash of any width between two letters or digits (U+2010 to
  U+2015, U+2212) reads as `-` on either side (the page's `99‐R98CR` held no `99-R98CR`), and that
  in the model's text a LaTeX command, a backslash and the lower-case letters after it, is no part
  of a value (`\pm20V` read as `pm20V`; a path's `\Q472` keeps its value). It is found where it occurs in the runs' text with whitespace removed,
  starting and ending outside the runs' own values, with the same sign (brackets read as a minus,
  an en dash too) and, where both show one, the same currency symbol and percent sign; brackets, a
  leading currency symbol and a percent sign count across a space or a gap the engine drew, a
  minus only touching: a split `1 234` binds
  `1234`; `12345` does not bind `1234`, nor `1.234` `1,234`, nor `(1,234)` `1,234`, nor `€980`
  `$980`. A value the engine ran into its neighbour with no space (`1983` read as `1983DODG`) is not
  found either: the rule is "exactly", kept until the ParseBench run measures its cost. The model's
  text is read with its tags removed and its HTML character references decoded.
- **A table row's values must be found on its own lines of the engine's, in the row's order, read
  left to right**: the line holding most of them, then most of the row's words, and the lines
  between it and the neighbouring rows' lines (a first or last row reaches one line past its own);
  a cell's words bind on those lines. A cell set on two lines binds, its second line on a neighbouring row's line too when it lies in
  the cell's column and the cell shows on its own line, while a swapped cell, a row
  shifted a column or a wrong value printed nearby does not bind; a swap between rows whose lines
  interleave may pass. Two rows swapped whole, labels kept, bind neither (review): each row's
  label, its words of letters no other row holds, lies on the other's own line and not on its own.
  A label alone on another row's line swaps nothing, since a table centres a label over the rows
  it spans and sets a header over two lines. **A box the model drew too small binds against the engine's table it
  overlaps**, or an engine block region of no more than half the page; never against the page at
  large, so a value copied from elsewhere stays unfound. **A box over half the page places
  nothing**: no line binds by it alone, though a table row still binds on its lines.
- **A chart's value not found is an `estimate`**, kept: a chart's values are read from its bars.
  **Its first row and the first cell of each row, its series and category names, are never
  `unsupported`**: they name and assert nothing, so one the engine did not read is unchecked.
  **The region is read where the engine's legible runs there hold a value or three words** and share
  a word or a value with the block, so a reply that is mostly wrong is checked as closely as one
  mostly right, while a font that maps its codes to other letters reads as nothing. There, a line with a value not found is `contradicted`, and a line of three words or more,
  fewer than half of them found, `unsupported`, a chart's text lines included; both are to be
  dropped, a table cell emptied rather than removed. **A table cell whose values off its row's
  lines the region holds elsewhere is `disputed` instead, and kept**: a total column the engine
  reads below its table, a code or a date the page prints once for rows the model repeats it in. A
  value the region does not hold, or a row swapped whole, stays `contradicted`. Both rules were
  calibrated on the product lane's ParseBench run, where the guard's drops cost 0.40 overall
  (tables -1.38 over 65 pages, charts -0.58 over 10). **In a block fewer than half of whose words the
  engine holds, such a line is `disputed` instead, and kept**: a reply that much at odds with the
  engine is as often the engine's misreading as the model's. A line binds where all its values are found,
  or, holding none, half its words; any other line is unchecked. Where the region was not read,
  every line but a chart's estimates is kept unchecked. A `/ToUnicode` mapping codes to wrong but
  valid characters cannot be told from the record, and its text is read as the engine's.
- **A reply the server cut at its cap** (`finish_reason` `length`) loses its last block: the page is
  `loop` where that block ends in four or more copies of one string of 1 to 400 characters, 64 or
  more in all, and `truncated` otherwise. An unusable reply is said by the page's outcome alone, not
  as an `assurance` limitation, so an assisted record's `ground` stays the engine's.
- The profile's `assist` pin gains `guard` (`assist-guard-v1`), so an assisted record's
  `profile_sha256` moves; an engine-only one's does not. The seal holds the guard's bounds, a guard
  on exactly the blocks with a box, a value named on every contradicted and estimated line, and
  the cut outcomes, on reading a record too. Library: `AssistGuard`, `AssistFlag`, `AssistMark`,
  `ASSIST_GUARD_V1`. Draft schemas: the block's `guard`, the two outcomes, the pin's `guard`.
- Nothing projects the blocks yet; the projection reads these marks. ParseBench: measured with the projection (decisions to come).
- Measured on decision #123's replies to 1,567 ParseBench pages, attached to this build's records:
  98,040 lines bind, 1,751 are contradicted, 86 unsupported, 629 disputed (kept), 23,847 chart
  values estimated and 31,551 unchecked (the fourth review's line rule made 11 chart values the
  engine reads a digit per line estimates and left one disputed line unchecked; its swap rule
  fires on no row); 19,985 lines sit in the 30 dropped last blocks. After the calibration, 98,069
  bind, 732 are contradicted, 34 unsupported, 1,463 disputed, 23,847 estimated and 31,759
  unchecked: 1,019 table cells in 282 rows moved from contradicted to disputed, and 237 chart names
  from unsupported or disputed to unchecked or bound. After the three value-matching fixes, 98,208
  bind, 623 are contradicted, 35 unsupported, 1,429 disputed, 23,850 estimated and 31,759
  unchecked: 108 contradicted lines and 34 disputed ones bind, one paragraph line the page wraps
  after `2019—` is newly contradicted, and three chart years the page prints as a range become
  estimates. The loop rule fires on 14 of the 30
  capped replies and on none of the 1,537 others. Engine-only output is byte-identical to decision
  #145's build on the gate's 113 documents and opendataloader-bench's 200.

### A drafting model's replies attach to the record as `Proposed` blocks (decision #145)

The first step of the assist lane: a model that reads page images may propose text, and its text is
never evidence. **Engine-only output does not move**: without the new flag every `extract`,
Markdown and HTML byte is what it was, and so is every profile's hash.

- `extract --assist-answers FILE` reads a replies file another process wrote, checks that it
  answers this PDF, and attaches the model's blocks under the record's one new optional key,
  `assist`. The output is a function of the PDF and FILE alone, and two runs give the same bytes.
  `--assist-model ID[@VERSION]` names the model FILE must come from; a version left out is not
  compared.
- The replies file holds `ethos_assist_answers` (1), the source's digest, the renderer
  (`ethos-parser-assist 0.1.0; hayro 0.7.1; pages-400dpi-5mp-v1`), the request
  (`lightonocr-3-grounding-v1`), the model's `id` and `version` and, optionally, `asked` (the id
  the request named, which `ethos-parser-assist` resumes the file under and the record does not
  keep), and per page asked its number, its rendered size in centipoints (`points`), its `dpi`,
  pixels and pixel digest, and either `reply` with `finish_reason` or `error`. Unknown fields are
  refused.
- A file that does not answer this PDF is refused by name: `assist-answers-unreadable` (an empty
  model id too), `assist-answers-other-source`, `assist-answers-other-renderer`,
  `assist-answers-other-request`, `assist-answers-other-page` (a page past the document's last, or
  rendered more than a point from the box it shows) and `assist-answers-other-model`. A model id
  that is a file path — starting `/`, `~`, `.` or a drive letter, or holding a backslash, as a
  server started with a local `--model` reports it — is refused `assist-answers-model-is-path`, so
  no home directory lands in a record; one naming this engine's processor or recognizer, in any
  case, `assist-answers-model-is-processor`. A file over 64 MiB, or a reply of more than 2,048
  block markers, is refused `assist-answers-over-budget` before it is read whole. Office and image
  bytes are refused `assist-not-pdf`; a record already assisted, or read under another profile,
  `assist-base`.
- A reply to a page the document has and the record does not list — cut by `--max-pages`, or not
  read — is left out, and its page number kept under `assist.pages_left_out`: a block hangs on a
  listed page.
- Each reply is read into blocks by ParseBench's rule for LightOnOCR's grounding replies — label,
  continuation, box on the 0-1000 grid (clamped, an inverted side swapped) and text — but for box
  digits, which are ASCII only where ParseBench's `\d` takes any script's. Blocks are not nodes,
  so `ground`, `locate` and `elements` never see them; each is `m`-numbered and of derivation
  `proposed`. Nothing projects them yet.
- The profile gains one optional pin, `assist` (rule `assist-lightonocr-v1`), on the base or the OCR
  profile, so an assisted record's `profile_sha256` is its own. The seal holds what the merge
  writes, on reading a record too: every block `proposed`, its id `m` and a number used once, its
  box on the grid with no side inverted; pages declared, in page order, once each, an unanswered
  one with no block; the model's id neither empty, a path, nor the engine's own.
- Library: `ethos_parser_core::attach`, the `assist` module's record types and constants,
  `AssistPin` and `Profile::with_assist`. Draft schemas: the profile's `assist` pin and the record's
  `assist` key.
- Measured: engine-only output byte-identical on the gate's 113 documents and opendataloader-bench's 200; decision #123's stored replies to
  1,567 ParseBench pages read into exactly the 22,355 blocks ParseBench's own parse gives (11 more pages
  are PDFs the engine refuses without assist).

### The assist binary asks a model server, through the system `curl` (decision #144)

`ethos-parser-assist` gains `ask` and `check`. Requests go through the system `curl`, run as a
subprocess, so no HTTP crate enters any lockfile ([`docs/37-ASSIST-TRANSPORT.md`](docs/37-ASSIST-TRANSPORT.md)).
**The engine is unchanged**: no root crate, lockfile or output moves, and nothing spawns `ask` yet.

- `ethos-parser-assist ask SERVER FILE PAGES [MODEL] <PDF` renders each page asked and sends it to
  `SERVER/v1/chat/completions` as decision #123 asked it. It writes the replies to FILE, the file
  `extract --assist-answers` reads, as canonical JSON with no address, key or timing, so the same
  replies give the same bytes. FILE is replaced after each page, so a stopped run resumes: replies
  are kept, and errors are asked again. Without MODEL, the one model `GET /v1/models` lists is used.
  FILE keeps the id the request named (`model.asked`) beside the one the server reported; once it
  holds a reply, a MODEL that is neither is refused `assist-answers-other-model` before any page
  is passed over (review: another model's replies were kept, exit 0, where no version was named),
  so a server's alias resumes under either name.
- `ethos-parser-assist check SERVER [MODEL]` asks for a committed test page of made-up content and
  says whether the server's replies are read as `lightonocr-3-grounding-v1`: exit 0 ready,
  1 `reply-format-not-read`, 2 unreachable. It warns when the model id is a path.
- The API key is read from `ETHOS_PARSER_ASSIST_KEY` only, and reaches curl on its stdin, never in
  argv, curl's environment, on disk or in any output. It goes only to an `https://` server or to
  loopback: to an `http://` server elsewhere the request is refused `key-needs-https` before curl
  runs (review: the header crossed the network in clear). Without a key, plain `http://` to
  another machine stays allowed: the request holds no secret, and a model server on the local
  network is commonly served so.
- The page reaches curl on a pipe, so no file holds it, even when a run is killed. `ask` and
  `check` are therefore Unix-only for now; elsewhere they are refused `curl-not-run`.
- A server on loopback — `localhost`, any address of 127.0.0.0/8 in dotted decimal, or `[::1]` — is
  never reached through a proxy, whatever the proxy variables say: its `noproxy` is `*` (review:
  `127.0.0.1` was listed, which curl matches exactly, so `127.0.0.2` went through the proxy; a CIDR
  mask needs curl 7.86.0). Any other server is reached as the user's proxy settings say. curl
  follows no redirect, reads SERVER as no glob, and takes a reply of 64 MiB at most.
- Failures are named: `server-unreachable` (exit 4), `curl-not-found`, `curl-not-run`,
  `key-needs-https`, `timeout`,
  `http N`, `reply-unreadable`, `reply-too-large`, `curl-exit-N`, `curl-killed`,
  `body-not-written`, and `reply-capped`, where a reply cut at `max_tokens` is kept with
  `finish_reason: "length"`.
- `docs/37-ASSIST-TRANSPORT.md` scopes the exception to the no-network rule to this binary's
  subprocess `curl`; both `deny.toml` files keep every network ban. `assist/README.md` gives the
  setup: the Mac (MLX) steps of the 2026-11-14 run in which the model read ParseBench's pages
  drawn by hayro, and Linux (vLLM) steps not yet run here.
- Tested, not yet measured on a server: 34 tests against a fake server on 127.0.0.1 (request bytes, the key in neither argv nor curl's environment and refused for `http://` off loopback, proxy variables bypassed for loopback, `127.0.0.2` too, no redirect followed, globs off, a 64 MiB reply cap, every page error, resume, another model's name refused before resume, two runs identical); a fresh security review's findings are fixed. `ask` and `check` need `/dev/fd` (macOS, Linux); elsewhere they are refused `curl-not-run`.

### The assist lane's binary, `ethos-parser-assist`, renders pages (decision #143)

A new binary, built in its own workspace, `assist/`, on the recognizer's toolchain (1.98.0) with
its own `Cargo.lock` and `deny.toml`. Nothing calls it yet, and it has no network code. **The
engine is unchanged**: no root crate, lockfile or output moves.

- `ethos-parser-assist render PDF PAGE OUT.png` draws a page with hayro 0.7.1 by decision #123's
  rule, `pages-400dpi-5mp-v1`: dpi = min(400, floor(sqrt(5e6 / inches))), pixel sizes rounded as
  Ghostscript rounds them, a Lanczos shrink past 5e6 pixels, and the CropBox. It prints
  `dpi width height`.
- `ethos-parser-assist identity` prints one JSON line: the `renderer` string
  (`ethos-parser-assist 0.1.0; hayro 0.7.1; pages-400dpi-5mp-v1`) and the request format the lane
  will read.
- `cargo deny --manifest-path assist/Cargo.toml check` runs in `ci/gate.sh` and CI. It allows
  Apache-2.0, MIT, BSD-3-Clause, Zlib and Unicode-3.0, and copies the root's network bans.
  `ci/gate.sh` gains an eleventh step, `ci/assist.sh` (fmt, clippy and the tests in `assist/`, on
  its pinned toolchain), and CI's `check` job runs it as well. `ci/forbidden-tokens.sh` scans
  `assist/` too.
- Measured: page 1 of the 379 ParseBench PDFs sampled by the 2026-11-14 run in which the model read
  pages drawn by hayro renders byte for byte as that run's renderer drew it, which scored within half a point of Ghostscript's pages on every ParseBench dimension with the reference model (100-page samples); engine output is untouched.

### A table the next page goes on with is one table (decision #142)

Markdown, HTML and `elements` wrote one table a page, so a table running onto a second page read
as two. **The representation is unchanged**: both table records stay as read.

- A table goes on from the one before it, a false join being the worse failure, only where all
  of these hold: both were read off the page (`ruled-rects`, `stroke-ruled`, `unruled-align`,
  `whitespace-tracks`), with rows and columns, and stand in `tables[]` in reading order; the
  second is on the very next page, of the same size and rotation, with as many columns; between
  their runs lie only running heads and folios another page repeats at the same side and place
  (as `--drop-furniture` reads them), `/Artifact`s, blank runs, annotations and form fields —
  never an inferred heading, a caption, a note or text; the running head over both pages reads
  the same, digits and all, and so does the running foot but for a folio (a number one greater
  on the second page, as a page number is), so an account, a schedule or a section named
  in either ends the table; no picture stands below the first or above the second but one placed
  at the same place on another page, as a logo is; the first reaches, within the height of the second's
  first row under its header (the row that did not fit), the lowest point the document's body
  text or tables reach on a page of its height; and **the second's
  first row repeats the first's header cell for cell**, spans and all. Where an author's tree
  cites either table, only the tree joins them: the header's own cells inside a `/TR`, cited
  again on the next page, as Chrome prints a long table. Three pages join twice.
- The second's rows follow the first's; the furniture between them is written after the table.
  Each join is counted under `tables-joined-across-pages-v1` in the structural census. The
  element view gives one table element: cells on a later page carry `page` and their own box,
  and `continued` names the records joined in (draft schema updated).
- A repeated header row is left out, counted under the census bucket
  `repeated-table-header-not-projected-v1`; `--keep-repeated-header` keeps it (decision #151,
  above).
- Folded into `markdown-blocks-v14`, `html-blocks-v14` and `elements-units-v1`, which no release
  carries yet; no `profile_sha256` moves. Measured: ParseBench and opendataloader-bench byte-identical (every page of both is one page); on the gate's documents with their structure trees stripped, 50 joins in five NIST publications, each read and each a real continuation, none false; the review probe and the made-up four-page statement read as one table; three rounds of review with made-up PDFs found no false join left in the cases the known limits do not name.
- Known limits: **a continuation that does not repeat its header stays a table of its own** —
  on an untagged page nothing else tells the rest of a table from a new table drawn on the same
  grid, so a header that is not repeated, or repeated in another case (`ITEM` under `Item`),
  keeps two; so does a running head printed on one page only (a two-page document whose first
  page carries a title instead), a page number in the running head, running heads that
  alternate between odd and even pages, a picture between that no other page repeats at its
  place, and a first table that stops more than the next page's first body row short of the
  lowest point the body reaches anywhere in the document (a short label row the producer kept
  with a taller row after it keeps a real table two; and the floor is the whole document's, so in
  a short document a table ending mid-page can still reach it). A tagged table whose next page
  does not cite its header again stays two.

### Labels heading recurring sections head an untagged document nothing else heads (decision #140)

Rule id `heading_inference_rule` `type-size-v7` -> `type-size-v8`; `profile_sha256` moves.

- The label tier (decision #47) reads a bold line set tight over the text it names as a label,
  level 7, written as a bold line. On a document no line of which is set large or stands apart,
  nothing ranks above its labels, so nothing was written as a heading at all. There, on a document
  that declares no author structure, a label that heads a section is now level 1 — a `#` line, an
  `<h1>`, a `section-header` in `elements`: the last inked run before it is not bold, the next inked
  run is in no bold and does not run in along its line, the line below that is in no bold either,
  and another such label in the document shares its font and size. Every other label stays at
  level 7 — a form's captions, a resume's contact labels, an invoice's `Bill To`, a caption, a bold
  line inside a paragraph, one label alone — and so does every label of a tagged document or of one
  a line of which ranks: those read byte for byte as before. The limitation still counts these
  lines as labels.
- Measured: opendataloader-bench MHS 0.6285 -> 0.6378 over #141 alone, none down.
  Without the recurrence clause MHS read 0.7024, with `#` lines on twelve made-up forms, invoices
  and resumes; the shipped rule writes none there (`docs/measurements/headings/README.md` §15).
- **Known limit**: a font is the name its page gives it, so labels on two pages naming different
  fonts `F1` at one size recur as one style.

### A heading set a marked-content sequence to a word is one heading line (decision #141)

Folded into `markdown-blocks-v14` and `html-blocks-v14`, which no release carries yet; no rule id
and no `profile_sha256` moves, and the representation does not change.

- On a page whose marked content no structure tree cites (`pdf_mcid` locators, on 143 of
  opendataloader-bench's 200 documents), both projections joined a run of another sequence only
  where a tagged parent licensed it, so a producer that opens a sequence at each word wrote a
  heading's number and each of its words as a `#` line of its own, and a heading set on two lines
  as two. Two runs read as headings or labels, neither cited by a tree, now join by the clauses that
  join an untagged page's heading runs: the heading's next line in its unit, a label's lines, a
  section number and its title, words of one unit set apart on one line. A run a tree cites joins
  only as the tree says, and body text keeps its blocks.
- Measured (strict comparison): opendataloader-bench, #141 alone, MHS 0.5903 -> 0.6285,
  16 documents up and none down; NID 0.8918 -> 0.8921, 26 up and none down; TEDS unchanged.
  ParseBench formatting and content unchanged on every page. With #140: MHS 0.6378, 17 up and none
  down; NID 0.8922, 27 up and none down; ParseBench formatting, content and layout unchanged on every
  page; the gate documents' Markdown byte-identical.

### Text a reader does not see is flagged three more ways, and can be left out on request (decision #139)

Rule id `page-observations-v5` (was `-v4`); the PDF `profile_sha256` moves. Default Markdown and
HTML text is byte for byte what it was; their artifact JSON carries the new `profile_sha256`.
`extract` and the representation gain the new findings, and `overlay` draws a box on each newly
flagged run.

- **Three new findings**, each a `TextFinding` on the run and a count under its own code; like
  `invisible-render-mode` and `off-page`, none removes anything. `tiny-text`: the rendered em,
  the text rendering matrix's vertical scale before `/UserUnit`, is under one point (a Type 3
  font whose `/FontMatrix` is not the 1/1000 default is not measured). `hidden-layer`: the run is
  inside a `BDC /OC /name` sequence, or a form whose `/OC`, naming an optional-content group the
  catalog's `/OCProperties /D` switches off, by `/OFF` or by `/BaseState /OFF` without `/ON`. An
  `/OCMD` is not evaluated: its runs are counted under
  `optional-content-membership-not-evaluated`. `fill-matches-background`: the run, filled
  (`Tr 0` or `4`) in a device colour, has the fill operands of the one rectangle a fill painted
  last beneath its glyphs (baseline to 0.7 em) and covering them, or is exactly white where
  nothing was painted beneath them. Any other paint touching them — an image, a shading, an
  unresolved XObject, a stroke of any shape widened by half its width, a fill of any other path,
  or a fill under a `gs` (not resolved; PowerPoint lays a fully transparent black box under its
  text), under a clip that is not one rectangle — a clip path of a second subpath, which may cut a
  hole, among them (review) — or under text set as a clip (`Tr 4` to `7`) —
  makes the background unknown, and nothing is flagged; nor is a run under a `gs` that blends,
  masks, sets a fill alpha or is not resolved. Paint in a layer switched off is not paint; paint
  is cut to the known clip and to each form's `/BBox`; a run the page clips away is not
  compared, nor one with no known advance (no widths, a predefined CMap) or in a Type 3 font; a
  glyph painted as a box is not read as one, and a white fill painted through a mode-7 clip shows
  the clip's text. Whitespace carries none of the three. A fill's colour is recorded only where
  its path is one rectangle and nothing else: a second subpath, a rectangle drawn with each corner
  named twice among them, may cut a hole. A string spread a glyph a run (decision #102) is
  compared glyph by glyph, each glyph's own box against what lies beneath it. A form's `/BBox`
  numbers are read through their references, and a box of other than four numbers is none.
  What was painted is indexed by 32-point and 512-point cells, so a page of many paths is not
  compared path by path with every run; many large paints in the cells a run's glyphs lie in are
  still each looked at. Each `ET` gives effect only to the clips set since the one before it, so
  a page of 100,000 mode-7 text objects reads in 0.7 s, where it took 14.3. The mode-7 clips
  standing are indexed by the same 32-point cells (review), so a paint or a spread glyph reads
  only those in its own cells, and a `Q` or a form's end forgets the last ones set: after 100,000
  mode-7 objects, a string of 100,000 glyphs spread a glyph a run elsewhere reads in 1.2 s where it
  took 20.3, and 100,000 `q Q` pairs in 0.8 s where they took 15.4; after 50,000, 50,000 small
  fills elsewhere take 5.7 s where they took 11.9, as long as beside 50,000 runs that set no clip.
  An area spanning more than 64 cells still reads every clip standing.
- **`invisible-render-mode` narrows for mode 7**: a run set in `Tr 7` carries it only where
  nothing is painted, after `ET`, through the clip it sets and over its glyphs, so a heading
  filled with a shading is not hidden and a clip nothing paints through still is. Text in a layer
  switched off, or kept from the page by a known clip, paints nothing through it, and a spread
  string's glyph shows only what is painted over that glyph. A clip that has shown paint still
  clips (review): each `ET` intersects the clip in force with the box around its text object's
  glyphs set as a clip, in any of modes 4 to 7 (fifth review), until the `Q` that restores the
  state, so a later mode-7 run painted over only outside an earlier clip standing carries the
  finding. A Type 3 font's text, which mode 3 alone hides (32000-1 §9.3.6), carries no
  `invisible-render-mode` in mode 7: it paints, showing a clip it is drawn through, and sets no
  clip (fifth review).
- **Operands, never contrast.** Grey at 0.99 on white, a colour in `rg` over the same in `g`,
  and transparency are not flagged; `low-contrast-not-detected` stays on every profile and says
  so. OpenDataLoader's filters are not matched: they render the page and test a contrast ratio
  (off by default), drop line art as background, and call a box at most 1 high with a font of 5
  or less tiny.
- **`markdown --drop-hidden` and `html --drop-hidden`** (`ProjectionOptions::drop_flagged`) leave
  out every run carrying any finding, as though the page had not drawn it: the block around it
  goes on and a table cell keeps its other runs. A scan's text layer stays — a run whose
  findings are `invisible-render-mode` (with `tiny-text` or not), inside a placed image on a page
  its images together cover half of or more; a scan drawn as an inline image, or under half its
  page, is not one. A run whose one finding is `off-page` goes only where its measured box is
  known and misses the visible box: one whose box crosses the media box's edge has none and stays,
  so text wholly off the media box stays too. A run left out is no painting a later run copies
  (decision #110): text painted over a flagged copy of itself is written. Counted
  once under `flagged-text-not-projected-v1`; coverage balances. MCP and the SDKs do not offer it
  yet.

Measured: default Markdown and HTML text byte for byte what it was on ParseBench (with and without
OCR), opendataloader-bench's 200 PDFs, the gate and the made-up sets. On ParseBench the new
findings flag 1,075 runs in 42 documents as `fill-matches-background` and 41 runs in 13 as
`tiny-text`; `hidden-layer` fires on none; opendataloader-bench and the gate carry none of the
three. Default `extract` retires within 1% of the instructions it did on pages of 100,000 strokes
or fills. Three rounds of review with made-up PDFs, rendered with Ghostscript, found no visible
text left out in the cases the limits above do not name.

### On request, a line opening with a list marker is a list item on an untagged PDF (decision #138)

The owner approved lists on untagged PDFs behind a flag. **Off by default, and off is byte for
byte the output before it**; no rule id and no `profile_sha256` moves.

- `markdown --infer-lists` and `html --infer-lists`, and the library's `ProjectionOptions`
  field `infer_lists` (`to_markdown_with`, `to_html_with`). On a document that declares no author
  structure, a layout unit opening with a list marker — a bullet, or a number of up to three
  digits or one letter closed by `.` or `)`, the units rule's own pattern, now shared — projects as
  a list item: `- ` and the marker as the page drew it, or an `<li>`, holding the rest of its
  unit even where a word processor drew the bullet in a marked-content sequence of its own. Its
  depth comes from where the marker stands against the items open before it, no more than one
  under the open item, and a list going on at the top of the next column starts again at the top.
  A marker run alone opens an item only where the next run stands apart from it, so a number
  drawn as `82.` and `65` is none. **A list is two items or more**: a marker line with no other
  next to it (an initial, `K. For the first time`; `(x) in time`) stays a paragraph.
- Inferred, never declared: the representation is unchanged and carries no list. Each item is
  counted under `list-items-inferred-from-markers-v1` in the structural census. An inferred
  heading stays a heading; furniture, a table's runs, a tagged list and an office document's
  numbering are untouched. MCP and the SDKs do not offer it yet.
- Known limits: consecutive numbered lines at body size (`1. Introduction`, `2. Methods`), a unit
  opening `- ` or an initial next to a real item, and rows of an undetected table opening `1.` read
  as items; a decimal (`1.5`) and a section number (`2.3.1`) do not, nor do the roman `ii.`
  through `iv.` (a marker is one letter, so `i.` and `v.` open items and the rest do not). An item
  is written `- 2. x`, as a tagged one is, which CommonMark renders as a bullet holding an ordered
  list starting at 2.
- **NID does not measure list correctness**: it falls with the flag even where every item is
  right, since the item syntax adds characters the ground truth may not hold (`- 1. x` against
  `1. x`).
- Measured: Default output byte-identical on opendataloader-bench and the gate. With the flag, 35 of opendataloader-bench's 200 documents gain 226 items; NID 0.8918 -> 0.8917, MHS 0.5903 unchanged at four places, overall 0.8005 unchanged at four places: a correct list still costs NID where the answer key writes `1. x` and the projection writes `- 1. x`..

### One element view for consumers: `ethos-parser elements` (decision #137)

New artifact `ethos.parser.elements.v0`, rule `elements-units-v1`, draft schema
[`elements.draft.json`](docs/draft-schemas/elements.draft.json). Every other output is byte for byte
what it was, `profile_sha256` included: the rule id travels on the artifact, not the profile.

- **`elements <representation>` or `elements --source <file>`** writes a document's items as one
  flat list: each with `label` (`text`, `section-header` with its `level`, `page-header`,
  `page-footer`, `table` with its cells, `picture`, `form-field` since decision #163), `page`, `bbox`
  in centipoints from the page's
  top-left, `text`, and the `node_ids` it covers, in page order and reading order. A page-less
  source (DOCX, XLSX, …) has no pages and no boxes; a DOCX paragraph is one element and a
  workbook's sheet a named `table`. A Word header's or footer's paragraph is a `page-header` or
  `page-footer`, and a heading a DOCX, ODF or EPUB file declares a `section-header` at its level,
  as both projections read them.
- **Nothing is dropped silently.** Every node is in one element or under `omitted` with its reason
  (`no-measured-box`, `whitespace-only`, `annotation`, `image-not-painted`,
  `figure-not-measured`; `form-field` until decision #163 made each field an element), and one
  line on stderr counts them.
- **No rule of its own.** It began as ParseBench's adapter view: `ground`'s blocks joined by
  `layout_unit`, labels from page furniture, then a tagged role path, then an inferred heading;
  tables and figures as the record states them. It departs where the adapter was wrong for a
  consumer: a DOCX paragraph is one element, the label tier is `text`, the role path is read after
  the `/RoleMap`, and a table with no box is one element. On all 456 ParseBench layout PDFs
  `extract` reads, 26,721 of the adapter's 28,717 items are equal in page, label, box and text; the
  other 1,996 are label-tier lines. No existing output changes: `elements` is a new subcommand.
- Library: `ethos_parser_core::to_elements` and its types (`docs/PUBLIC-API.md`). No MCP tool and
  no SDK function yet.

### A DOCX's headings, list items, tables, headers, footers and footnotes are read as declared (decision #136)

Folded into `docx-document-order-v3` and `docx-wt-verbatim-v4` (decision #130's, which no release
carries yet) and into `markdown-blocks-v14` and `html-blocks-v14`. The DOCX profile names a new
table rule, `docx-tbl-v1`, under the optional `table_detection.office` key decision #135 added,
and turns `capabilities.tables` on, so its `profile_sha256` moves; PDF profiles still omit the
key, so theirs do not, and no PDF artifact moves.

- **Headings, where the file declares a level.** A paragraph's own `<w:outlineLvl>`, or its
  style's in `word/styles.xml` through the `<w:basedOn>` chain, or a built-in style name
  `heading N`, gives the run's `office_run` attributes a `heading_level`, projected as
  `#`..`######` and `<h1>`..`<h6>`. A styleId alone (`Heading1`) is never read as a level, `Title`
  declares none, and a level past six projects as a paragraph, counted under
  `heading-level-unrepresentable`.
- **List items, never their numbers.** A `<w:numPr>`, the paragraph's or its style's, gives
  `list_level` (its `<w:ilvl>`) and projects as an item at that depth, written `- `: the `1.` or
  `a)` Word renders from `word/numbering.xml` is in no byte of the paragraph.
- **Tables.** A `<w:tbl>` is a `tables[]` record: a row per `<w:tr>`, a cell per `<w:tc>` on the
  table's grid (`<w:gridBefore>`, `<w:gridSpan>`), a `<w:vMerge>` continuing the cell above
  extending it, a nested table its own record. `Extracted`, geometry typed absent, and its `page`
  is the part it was read from. Both projections write it as they write any table. It spends the
  document's one slot budget (decision #135): a table that would pass what is left is not built,
  counted under `office-tables-not-built`, and its runs read as paragraphs. The DOCX profile no
  longer declares `tables-not-extracted`, and, as an XLSX or PPTX profile, measures no ink, so
  does not take `undrawn-table-edges-not-supplied`.
- **Headers, footers and footnotes are read.** Each header a section references comes before the
  body, once, each footer after it, then the footnotes, each bound by relationship and parented by
  a part id of its own. Header and footer runs carry `furniture`, so `--drop-furniture` leaves
  them out, counted under `page-furniture-not-projected-v1`. A footnote's number is rendered and
  is not written, and a separator or continuation notice is passed over by its `w:type`. A `first`
  header or footer is read only where its section states `<w:titlePg/>`, an `even` one only where
  `word/settings.xml` states `<w:evenAndOddHeaders/>`, since Word shows neither otherwise. A
  header, footer, footnotes or styles part that will not read is counted, whatever its name, and
  the rest of the document is read. Endnotes, comments, and a header, footer or footnotes part
  nothing references or Word does not show are still counted under `office-parts-not-read`. **With
  `--drop-furniture`, a resume whose name sits in its page header loses it**, as the option asks;
  a table in a header or footer goes with it, counted.
- **List depth** steps in one level at a time: an item opens at the top with no list open, one
  level under the open item where its `<w:ilvl>` is deeper, so a list starting at level two is no
  indented code block and a jump from one to four no lazy text; and an item goes back out to the
  depth its `<w:ilvl>` was set at, so levels 2, 3, 2 set the third beside the first.
- **A layout table is written as its blocks.** A `<w:tbl>` with a cell holding two paragraphs or
  more with text, or holding a nested table, as a Word resume laid out as a table does, projects
  row by row and cell by cell, a paragraph a block, a heading or a list item as outside a table,
  a nested table in place (a grid of its own where it is one); counted under
  `layout-table-as-blocks-v1`, new. Its `tables[]` record stays: the file states a table, and only
  the projection chooses blocks. A grid table, one paragraph a cell and nothing nested, stays GFM.
  **Known limit**: a table nested in the last cell, after every run of the outer table, is not
  seen to be nested.
- **A table with no run in it** is not written at the document's end; it is counted under
  `gfm-table-not-projected-v1`. A cell's paragraphs are joined with one space where neither side
  holds whitespace.
- **Known limits**: a `<w:numPr>` naming no numbering in `word/numbering.xml` still projects as a
  list item; a `<w:vMerge>` continue with no restart above is a cell of its own; a deleted row
  (`<w:trPr><w:del/>`) is kept, its deleted text unread; `<w:tblGrid>` and `<w:gridAfter>` are not
  read, so the grid's width is its widest row.
- **Library**: `OfficeRunAttributes` gains `heading_level`, `list_level` and `furniture` (each
  omitted when absent) and derives `Default`; `TableDetection` gains `office`;
  `TABLE_DETECTION_DOCX_V1`. In `ethos_parser_office::docx`: `read_part`, `read_styles`, `Styles`,
  `ParagraphProperties`, `Table`, `Cell`, `Reference`, `even_and_odd_headers`,
  `Run::paragraph_properties`, and `MainPart`'s `tables` and `references`.
- **Measured**: the made-up Word resumes: headings at their level 0 -> 150 of 150, list items
  marked 0 -> 190 of 190, table rows 0 -> 60 of 60, header, footer and footnote 0 -> 20 of 20
  each, the name 10 -> 20 of 20; the financial set's DOCX table rows 0 -> 69 of 69, totals 7 -> 19
  of 19, header and footer 0 -> 5 of 5 each. Nothing falls. ParseBench and opendataloader-bench (PDF) unchanged; on the owner's private real Word resumes the tuning set keeps every field and gains contact details read from footers, and the held-out set loses one name and one company (accepted by the owner on 2026-11-14).

### A workbook's sheets and a slide's tables are tables, and a number shows as its format displays it (decision #135)

Rule ids `xlsx-sheet-table-v1`, `pptx-tbl-v1` and `xlsx-number-format-v1` (was
`xlsx-stored-value-verbatim-v3`); the XLSX and PPTX `profile_sha256` move. PDF and DOCX output is
byte for byte what it was, profiles included.

- **Each worksheet is one table.** Its cells sit at the addresses the sheet states, counted from
  the first row and column any of them holds, and a `<mergeCells>` range spans the cell it opens.
  `tables[]` holds one record per sheet with text: `extracted`, no geometry, the locator
  cross-check `not_applicable`, `detection_rule` `xlsx-sheet-table-v1`, its `page` the sheet's
  part id. Every cell is still one node, addressed `{part, sheet, row, column}` as before.
- **Each `<a:tbl>` on a slide is one table**, read from `<a:tr>` and `<a:tc>`, `gridSpan` and
  `rowSpan`, a span reaching no further than the rows and columns the table states. Its runs are
  nodes now, where the frame was counted under `office-parts-not-read`; a frame holding a chart,
  SmartArt or an object still is, and so is a cell before any `<a:tr>`. A cell's record text is
  its paragraphs joined by one space where neither holds whitespace at the seam, and a paragraph's
  runs as they stand, as the projections write them (`Revenue FY2026`; `Rev` and `enue` are
  `Revenue`), but for an `<a:br>` between two runs, which parts them as a paragraph's end does
  (`North<a:br/>America` is `North America`, where it read `NorthAmerica`). The break holds no
  text, so the run after it records it: `OfficeSlideRunAttributes.line_break_before`, written only
  where true, on a run in a table cell (a shape's runs are blocks of their own). A row or cell in an `<mc:AlternateContent>` branch passed over is no row or cell of
  the table, though the locators count it.
- **A cell under a merge takes no slot**: one the file marks `hMerge`/`vMerge`, or whose slot an
  earlier cell's span covers, or that a sheet's `<mergeCells>` range covers and does not open,
  whatever the range's first cell holds and wherever the sheet lists the cell. Its text stays in
  its node, projected after the table, and is counted under `office-covered-cells-not-placed`,
  new.
- **`PptxLocator` gains `row` and `column`**, optional and written only for a run in a table cell:
  the 1-based `<a:tr>` and `<a:tc>`. With them, `shape` is the 1-based position of the
  `<p:graphicFrame>` among the part's graphic frames, and `paragraph` and `run` count within the
  cell. Every address a deck had before keeps its spelling; a reader that denies unknown fields
  refuses a cell's run rather than reading a frame's position as a shape's.
- **A number cell shows as its number format displays it**, and keeps what it stores:
  `OfficeCellAttributes.stored_value`, optional, holds the `<v>` wherever `text` is the formatted
  value, and `derivation` stays `extracted` (the format is the workbook's own statement). Dates
  (built-ins 14–22 and `y`/`m`/`d`/`h`/`s`/`AM/PM` codes, English month and day names, the 1900
  system with its 29 February 1900 and the 1904 system), digit placeholders, grouping at the widths
  the code writes (`#,##,##0.00` is lakh grouping), `%`, literal text and `[$₹-4009]`, up to four
  sections and `[>=100000]` conditions on positive values. The value is first rounded to fifteen
  significant digits, as Excel displays a double (`0.22499999999999998` under `0.00` is `0.23`),
  then half away from zero on its decimal digits. A comma between digit placeholders groups by
  threes, except the Indian pattern (`#,##,##0`), written as the code writes it, as Excel shows it
  on an Indian locale. Seconds round up only where the code shows a time, so a date alone is never
  the next day. Built-in 14 and 22, which Excel shows in the reader's short-date order, are written
  `yyyy-mm-dd` and `yyyy-mm-dd h:mm`, an order this build chose, counted under
  `office-locale-dates-written-iso`, new.
- **Anything else is the stored value, counted** under `office-number-formats-not-rendered`, new:
  a scientific, fraction or elapsed-time code, a fill, a locale's own format, a non-English LCID
  with month or day names, a built-in the standard leaves to the locale, a condition on a negative
  value. A styles part that is missing, broken or names a format id that is no number refuses
  nothing: styled numbers show what they store, counted, and where the part is missing or broken
  every number is, since style zero's format is the part's to state too. A conditional format's
  `<numFmt>` (in `<dxfs>`) styles no cell. A string, boolean or error cell shows what it stores,
  as before.
- **Markdown and HTML** write a worksheet's table under its sheet's name: `# Ledger`, `<h1>`. The
  name is quoted from the locator every cell carries and is `syntax`, so a quote of it does not
  invert; no node is added for it. Folded into `markdown-blocks-v14` and `html-blocks-v14`, which
  no release carries.
- **`capabilities.tables` is true** for both profiles, `table_detection` gains the optional key
  `office` (written only where an office rule runs, so a PDF or DOCX profile is unchanged), and a
  table-reading profile that measures no ink does not declare `undrawn-table-edges-not-supplied`,
  whose rules read drawn ink. **One slot budget per document**: the tables of one workbook or deck
  span a million slots between them; one that would pass what is left is not built and is counted
  under `office-tables-not-built`, new; its cells stay nodes.
- **Measured** on `docs/measurements/financial-en` (XLSX column): table rows 0 -> 74 of 74, exact
  74 of 74, amounts verbatim 3 -> 82 of 82, dates 0 -> 20 of 20, `₹` beside its amount 0 -> 7 of 7,
  totals 0 -> 15 of 15, cell text 171 -> 292 of 292; DOCX and PDF unchanged on every check.
  PDF and DOCX output byte-identical on the gate, the engine fixtures and the review probes, so ParseBench and opendataloader-bench do not move.

### Repeated running heads and folios can be left out of Markdown and HTML, counted (decision #134)

No rule id and no `profile_sha256` moves: the default output is byte for byte what it was.

- **`markdown --drop-furniture` and `html --drop-furniture`**, on a representation or, for
  `markdown`, with `--source`. A furniture line — a page's consecutive runs on one baseline the
  reader flagged as its header or footer, or a tagged page marked `/Artifact` — is left out
  whole where another page's furniture repeats its text on the same side of the page and across
  the same place: whitespace aside, each run of digits read as one, so `Page 9 of 12` and
  `Page 10 of 12` repeat. A line set a run per word, or per letter, goes whole or stays whole,
  so a title set apart on one page keeps every word. A cover's year at its foot stays where the
  folios stand elsewhere. An `/Artifact` can be a watermark or a background's text, and one
  repeated so goes too. The block around a line left out ends there, and so does the list
  around it, so the blocks either side are the default's with the furniture's own cut out. The
  representation keeps every run.
- **Counted as `page-furniture-not-projected-v1`**, a new census bucket, so a consumer
  validating bucket codes against a closed list must add it. A run left out is counted whole,
  its whitespace and any U+0000 with it, and nowhere else; the census balances. The bucket
  appears only where the option left something out, and where it found nothing to leave out the
  artifact is the default one, so the bucket is the whole record of the option.
- **Library**: `to_markdown_with` and `to_html_with` take `ProjectionOptions`, non-exhaustive,
  built from `ProjectionOptions::default()` with `drop_furniture` set; `to_markdown` and
  `to_html` are those calls with the default. MCP's `markdown` tool and the SDKs do not offer it
  yet.
- **Known limits.** A numbered title at the head of each chapter's first page (`Chapter 1`,
  `Chapter 2`) reads as a running head and goes, and a year set where the folios stand goes with
  them. A folio in roman numerals (`ii`, `iii`) is not read as a number. Found beside it and left
  for its own decision: by default a body line ending in a hyphen is closed up with a flagged
  footer after it (`recalcu-` + `Confidential` reads `recalcuConfidential`), since the hyphen
  rule refuses a join across an `/Artifact` but does not read the furniture flag; with the
  option the footer is no longer there to join.
- Default output byte-identical on ParseBench, opendataloader-bench, the gate documents and the engine fixtures; with the flag, NIST SP 800-207 leaves out its running head and margin line on 56 pages and 50 folios (4,523 runs, 7,421 characters) and its first three pages lose nothing; the IRS forms lose nothing.

### A narrow band set on its neighbour's rows is read with them (decision #133)

Rule id `gutter-columns-v5`; `profile_sha256` moves.

- **Dates beside a job are read with the job.** A résumé's dates in a narrow column beside each
  job's first line, or flush right on it, cleared the 12pt gutter and overlapped the text, so the
  reading-order cut took them for a column and read every date after the last job. Two
  neighbouring bands are now one band when one is at most half as wide as the other, the other
  is a single column, three of every four of the narrow band's cells (lines no more than a
  leading and a quarter apart) start on the first line of one of the column's blocks, within a
  quarter of its leading, and end inside that block, and one such cell, with another below it,
  ends before its block's last line. A page whose only cut that was is read down its leading-gap
  slabs in the order the document drew them, never sorted by baseline; inside a column the joined
  band is read by its blocks, so each date follows its entry.
- Two bands of one measured width are never joined. A band holding several columns that a strip
  across them hides is no column to join, nor is a column of one value per line however marks are
  raised between them, nor a shorter column whose entries start level with its neighbour's. A
  sidebar keeps its column, at its own leading or on the body's grid, where its boxes run past the
  paragraphs beside them or start between their heads. `reading_order::columns`, which table
  detection reads, does not join. The half, the quarter and the three in four are chosen, not
  measured.
- Costs. A sidebar whose boxes each start level with a paragraph and end inside it, one ending
  before its paragraph does, is read as notes on those paragraphs: a skills sidebar beside a
  résumé's sections joins and is read in draw order or interleaved by slab. A page undivided by
  the join keeps the draw order inside each slab, so a date or label at the left drawn after its
  text is read after it, right before the next entry.
- Not caught: a label column as wide as its values, one label per value, and page numbers beside
  a contents list set at one leading.
- ParseBench: 5 of its 2,037 documents read differently (Ford p16, Marico p46, orbia p15, SERFF TX 838 and att10k: side heads, labels and figures now read with their rows) and every score is unchanged, with and without `--ocr`; opendataloader-bench byte for byte; the made-up resumes with a date column, dates flush right and right-hand dates read each date with its entry.

### A scan read without `--ocr` says so, and an image file's size is checked (decision #132)

No rule id and no profile field moves; `profile_sha256` is unchanged by this entry.

- **A page the OCR trigger takes is counted without the flag.** A page that shows no text and
  places one image read as a blank page under the default profile. It is now counted under
  `scanned-page-not-recognized`, by the reason `--ocr` would refuse it for before asking the
  recognizer (a filter, a mask, a colour space, a placement), or as `ocr-not-requested`. Markdown
  text is unchanged; the representation, and the Markdown and HTML artifacts'
  `representation_sha256`, move on such documents only: 72 of ParseBench's 2,024 extracted
  documents (69 not requested, 2 CCITT, 1 JPEG 2000), none of the gate's, the engine fixtures' or
  opendataloader-bench's 200. A page the trigger itself refuses (several images, an inline image)
  is not counted without the flag.
  Owner, 2026-11-14.
- **`extract`, `markdown` and `html` name every unread scanned page on stderr**, in one line: how
  many, each reason, and the flag for the pages not requested — `--ocr`, or on a record
  `extract --ocr` or `markdown --source FILE --ocr`. The Markdown artifact carries no limitation,
  so `markdown --source --ocr` on a CCITT or JPEG 2000 scan exited 0 with empty Markdown and said
  nothing. A recognizer's reason is written with control characters as spaces. MCP prints nothing.
- **`markdown RECORD --ocr` is a usage error**, as its help always said: the flag reads a source.
- **A filter the recognizer does not decode is named before the colour space is read**, by the
  recognizer's own rule — the first filter that is neither Flate nor a final DCT — and the image is
  not sent. A JPEG 2000 stream may leave its colour space to its own header, and such a page was
  refused `colour-space-not-read`. No `--ocr` artifact moves: the gate's, the fixtures',
  opendataloader-bench's and ParseBench's 2,079 files extract byte-identical with the flag.
- **An image file is refused when its header and the recognizer disagree on its size.** The page
  was built from the size the recognizer answered, unchecked. The header — a PNG's `IHDR`, a JPEG's
  first frame header, found past tables, fill bytes and stray bytes, a height of 0 stating none —
  is read before the file is sent: `image-size-not-read` where it states no size,
  `image-size-mismatch` where the answer differs. The committed PNG and JPEG scans hold the same
  nodes and limitations as before.
- ParseBench and opendataloader-bench scores unchanged, with and without `--ocr`; `--ocr` artifacts byte-identical on the gate, the engine fixtures, opendataloader-bench and ParseBench; 72 of ParseBench's 2,024 documents gain the page limitation without `--ocr` (69 `ocr-not-requested`, 3 naming the codec `--ocr` cannot read).

### A raised or lowered mark stays on its line (decision #131)

Folded into `markdown-blocks-v14` and `html-blocks-v14`, which no release carries yet.

- **No line break around a mark inside a line.** On a page that declares no structure, Markdown
  and HTML wrote a line break before and after every superscript and subscript, since a mark sits
  off its line's baseline and the two runs read as two lines of one layout unit:
  `The rate of interest` / `<sup>1</sup>` / `was revised`, and `notification.` / `<sup>1</sup>`.
  A mark and the run before it, and the run after it, now go on along the line with nothing
  between them, or one space where the page drew one — in either run's text, or a gap a word gap
  wide. A run on the next line still opens a line, so a line that a mark closes or opens on keeps
  its break: a run starting left of the run before it, or at its x, set back over its ink by more
  than a glyph — or, where that run's size has no measure, starting before its advance ends — or on
  a baseline two median glyphs or more from it, about an em where `scripts.rs` sets a script
  within half its line's em, measured from the glyphs the page draws rather than `font_size`, the
  `Tf` operand a page that scales its text by the matrix sets at 1. Counted as `layout-unit-line-joins-v1`, as
  the line break it replaces was. **Known limit**: in a column of vertical text whose glyphs the
  script rule reads as marks, a glyph set just right of the one above joins it.
- **Emphasis stays open where only the script changes.** An italic letter and its italic index
  drawn together wrote `*U**<sub>t</sub>*`, which CommonMark reads with its asterisks as text; with
  nothing between the two runs the span now stays open and only the script's element closes and
  opens, `*U<sub>t</sub>*`, and in HTML `<em>U<sub>t</sub></em>`.
- ParseBench content 0.6754 -> 0.6752 engine-only and 0.7550 -> 0.7548 with `--ocr` (2 pages up, 12 down; the owner accepted it on 2026-11-14: the scorer strips tags, so `Taha<sup>1</sup>` reads as one word where its answer key writes `Taha 1`), formatting, tables, charts and grounding unchanged on every page; opendataloader-bench NID 0.8916 -> 0.8918 and MHS 0.5902 -> 0.5903 (15 and 10 documents up, none down).

### A DOCX paragraph is one block, keeping its tabs and line breaks (decision #130)

Rule ids `docx-wt-verbatim-v4` and `docx-document-order-v3`, so the DOCX profile's
`profile_sha256` moves. The projection change is folded into `markdown-blocks-v14` and
`html-blocks-v14`, which no release carries yet.

- **A run holding only a tab or a line break is a node**, as is one holding only a no-break
  hyphen. Word writes a label's tab and a line break as runs of their own,
  `<w:r><w:tab/></w:r>`, and the reader left them out, so `Company Name` and `: Acme Ltd` had
  nothing between them. A run inside `<w:del>` still is not. `<w:ptab/>`, the positional tab Word
  sets a right-aligned date with, is a tab. Only an element directly in a `<w:r>` states a
  character, so a text box's tab stop is none.
- **A run after a text box is its own paragraph's.** A box's `<w:p>` sits inside a run of the
  paragraph anchoring it, and the counter gave every run after it the box's paragraph: a wrong
  locator, and `Ira Testcase` welded to `Experience` once paragraphs joined. And a run holding text
  either side of a box it anchors keeps both: the box's run took its place, so only the box's text
  was read. It stays one node at its own address, standing where it opens, before the box's runs.
- **One paragraph, one block.** Every DOCX run was a Markdown block and a `<p>` of its own:
  `Name:` / `Asha Patil`, and a sentence with one bold phrase in three. The runs one `<w:p>` holds
  are now one block, joined with a line break where the paragraph holds one between them, a tab
  where it holds one, a space for any other whitespace, and nothing where it holds none, so a
  word cut into runs stays one word. Counted as `block-element-run-joins-v1`.
- **A tab or a line break inside a run is kept**, where it read as a space: `Company Name<TAB>:
  Acme Ltd` and `Designation:<TAB>Senior Accountant` keep their tabs, an address its lines. This
  departs from `normalize`'s one space for a DOCX run alone. Whitespace a `<w:t>` does not
  preserve, holding a space, is the XML's own indentation and one space. A line break before a
  line CommonMark reads as a block of its own (`- item`, `1. item`, `#`, `---`, a fence, an HTML
  tag), read across the runs Word cut the line into, is one space, as decision #126 writes it.
- **Known limits.** `locate` finds no quote that crosses two runs of a DOCX paragraph, though the
  Markdown now shows them together: `locate-scalar-exact-v1` never crosses a block, and on a
  page-less document every run is a block. A page-less paragraph rule for `locate` is the
  follow-up. `ground` likewise stays one element per run. A `<w:sym>` symbol, a picture set inline
  and a ruby reading yield no text, so the words either side join with nothing between them
  (`Phone98765`), as they did inside one block before: the record cannot tell those runs from a
  tracked deletion inside a word or a field's end before its punctuation, where a space would
  split the word. PPTX is unchanged: its reader does not read `<a:br/>`, so joining a slide
  paragraph's runs would weld the words either side of a break. PDF output is unchanged.
- the made-up Word resumes in docs/measurements/office-resumes keep 240 of 240 expected lines whole (68 before; a tab-only run 0 -> 60 of 60, a break inside a run 0 -> 67 of 67), the bold-phrase sentence one paragraph in 20 of 20 (0 before) and every job's lines in 50 of 50 (16 before); the financial set's DOCX lines 60 -> 96 of 96 and the rupee sign beside its amount 15 -> 18 of 26. ParseBench and opendataloader-bench, PDF only, unchanged on every page.

### Chart, pie and stroke geometry no longer calls the platform's `hypot`

- Lengths in the chart, pie and line readers are exact integer roots, and a stroke's width and a
  slice's distances to its centre are taken in IEEE arithmetic alone, where `f64::hypot` called
  each operating system's own libm. An integer length of 2^25 centipoints or more, off any page,
  can differ by 1 cp from before: exact, where the old float was not. Output is byte-identical on
  the gate and engine fixtures, ParseBench's 568 chart PDFs and opendataloader-bench's 200;
  `atan2` in the pie reader still calls libm.

### Small pieces stay with their text on untagged pages (decision #129)

Rule id `line-units-v7`; `profile_sha256` moves.

- **A footnote mark set against its line's last letter is that line's.** A script had to lie inside
  its line, so a mark set after the last letter was a layout unit of its own and split its
  paragraph. It now joins where it starts no more than a quarter of the line's height past the
  line's end and ends no more than the line's height past it, so a run-in heading's text and a
  smaller aside set after a line stay lines of their own.
- **A list marker or a label set apart from what follows it stays with it.** A piece that is a list
  marker alone (`1.`, `(a)`) or ends in a colon (`Invoice No:`) ended short and was cut from the
  piece after it on its line; it now ends short of nothing where the piece after it is no such
  piece itself, so a label with no value does not take the next label's.
- **A list item's next line at its hanging indent continues it.** Set a line and a half below, it
  started more than its height right of the marker and was a unit of its own; a line within a
  quarter of its height of where the item's text starts after a marker alone in its run, opening
  with a word, now continues the item within the page's body leading and a twentieth more, or
  within its own height on a page that sets no leading of its own. A marker set in one run with
  its text sets no hanging indent. The quarter and the height are chosen, not measured.
- Geometry and punctuation alone: no list or paragraph role is read from layout, and a unit is not a
  list item.
- ParseBench visual grounding 0.5987 -> 0.5999 engine-only and 0.6312 -> 0.6325 with `--ocr` (12 and 13 pages up, 4 down), content unchanged at four places (5 pages down by at most 0.0007, where a numbered paragraph's `13.` and a label's value now join their text), tables, charts and formatting unchanged on every page; opendataloader-bench NID, TEDS and MHS unchanged (12 documents' Markdown moves, no score).

### Build and release

- **The Linux binary is built on `ubuntu-22.04`**, so it needs glibc 2.35 or newer (Ubuntu 22.04,
  Debian 12) rather than 0.65.0's 2.39, which came from two weak symbols. `ci/release-artifacts.sh`
  prints the highest `GLIBC_` version each Linux binary references and fails the release above
  2.35. GitHub supports that runner image until 2027-04-17.
- **Dependencies and workflow pins move without moving output:** `clap` 4.6.6 → 4.6.7, and the
  GitHub Actions the workflows pin by SHA — `actions/download-artifact`, `actions/setup-node`,
  `actions/setup-python`, `actions/upload-artifact`, `dtolnay/rust-toolchain`, `Swatinem/rust-cache`
  and `taiki-e/install-action` — each to its newer release. Every output hashes the same after the
  `clap` bump on the 638 PDFs of the identity set.
- **Every release archive carries `ethos-parser-ocr`** beside `ethos-parser`, where `--ocr` looks
  for it, and `NOTICE`, which now names the PP-OCRv5 models (Apache-2.0). The script builds the
  recognizer on its own pinned toolchain and adds one `extract --ocr` read of a committed scan to
  the fingerprint the four runners must agree on. The recognizer refuses an x86-64 CPU without AVX2
  and FMA, so the script asks Rosetta 2 to report them (`ROSETTA_ADVERTISE_AVX=1`); the local
  `x86_64-apple-darwin` pair then matches the arm64 fingerprint byte for byte. The engine's output
  is unchanged.

### Each tagged list item stays its own item (decision #128)

Folded into `markdown-blocks-v14` and `html-blocks-v14`, which no release carries yet, so no rule
id and no `profile_sha256` moves.

- **Two list bodies the file numbers are two items.** Both projections joined every body run at
  one depth into the open item, since two sibling `/LI`s share one role path, so NIST SP 800-218's
  four Executive Summary bullets, each its own `/LBody`, read as one item. Each body's object
  number, which the reader carries since decision #84, now tells them apart.
- A body still joins its own `/Lbl`, and one body's runs stay one item across its lines. A body
  set no lower than the open run's line joins it after a marker drawn in the `/LI` itself, as
  Chromium draws a bullet, and where it **reads on**: it opens lowercase with no label of its own
  (`b)`, `ii.` read across the glyphs it is drawn in, Word's `o`), as a column break carries a
  bullet to the top of the next column in a new `/LBody`. A body on the next line down, or one
  opening with a capital, a bullet or a number, is an item of its own.
- **The census counts only the guesses as guesses.** A join inside one numbered element now counts
  under `block-element-run-joins-v1`, as a paragraph's does; `gfm-list-item-run-joins-v1` counts a
  join where the file leaves either run's element unnumbered, and the two joins above. On the
  gate's NIST SP 800-218 every one of its list joins was inside one body. An untagged page
  projects byte for byte as before.
- ParseBench content 0.6753 -> 0.6754 engine-only and 0.7549 -> 0.7550 with `--ocr` on top of decision #126 (10 pages up, 1 down by 0.0004: a bullet continued at a column's top), formatting, tables, charts and grounding unchanged on every page; opendataloader-bench byte for byte, none of its documents tagged; NIST SP 800-218's list items 24 -> 55.

### Columns of prose are no table, and a header set flush left heads figures set flush right (decision #127)

Folded into `whitespace-tracks-v16`, which no release carries yet, so no rule id and no
`profile_sha256` moves.

- **Columns of prose written row by row are no table.** The whitespace rule took a grid the
  content stream wrote row by row for a table, so a two-column article whose stream writes each
  left line, then the right line level with it, read as a table of interleaved lines. A grid whose
  every column is running text, and whose first column is not short labels, is now refused in any
  order, and its lines are passed over down to the last that opens a line lower-case, so no shorter
  run of them stands either, and a table set right under them on their pitch and tracks, which grew
  into them, is still read. A table with a column of anything else keeps its row order, and so does
  one whose first column names every row in under thirty characters: a model's settings, a data
  dictionary. One side of two tables drawn side by side, which stood as one, is unchanged. This
  reverses one case decision #125 kept: three columns of prose on a drawn page.
- **A header set flush left over figures set flush right heads them.** `Qty`, `Rate` and `Amount`
  set where their columns' space opens sat on no track, and the nearest centres put `Rate` over
  `Qty`'s figures, so the header stood outside the table and its first row of figures became the
  header. Each name now heads the first column ending at or past its own end, where the names come
  out left to right and each starts past the column before. A name reaching back over the figures
  before it heads nothing.
- ParseBench (engine and `--ocr`), opendataloader-bench and DocuShell's 49 test PDFs are unchanged on every page; the review's probes of both shapes now read right.

### A tagged paragraph's next line keeps its line break (decision #126)

Rule ids `markdown-blocks-v14` and `html-blocks-v14`; `profile_sha256` moves.

- **A run that opens its block element's next line joins it with a line break,** where decision #84
  wrote one space. Chromium's export opens a marked-content sequence at every line, so a resume's
  fields read as one line: `Designation: **Relationship Manager** Company: ICICI Bank Duration: …`.
  Each field now keeps its line, inside one Markdown block or one `<p>`, as decision #109 keeps an
  untagged paragraph's lines.
- **One space still in a heading**, which an ATX heading must keep on one line; **on a line its column
  wrapped** (decisions #47, #81, #85); **from a bold run onto a bold run**, so a bold paragraph its
  column wrapped stays one span, unless the second is a label ending in `:` — `**Duration:** 2019`
  keeps its line; and **before a line CommonMark reads as a block of its own** — a list marker, `>`,
  `#`, a fence, an HTML tag, or a line of `=`, `-` or `|` alone, a marker its runs cut along the
  line, `1` and `. Led a team`, read whole — so HTML's one `<p>` and the Markdown agree. A soft
  wrap inside one sequence stays a space.
- **A short bold line over another bold line reads as one span**, `**ICICI Bank Relationship
  Manager**`: two lines alone cannot tell it from a wrap, since the second's first word would not
  have fitted after the first within either.
- **Any other span closes at the line's end** and opens again on the next: `*a*` over `*b*` is written
  where `*a b*` was, and so is a script.
- The join is unchanged, so `ground`, `locate` and the census are too; an untagged page projects byte
  for byte as before.
- ParseBench: content 0.6750 -> 0.6753 engine-only and 0.7546 -> 0.7549 with `--ocr` (16 pages up,
  5 down by at most 0.0024; the words are the same, only line breaks move), formatting 0.5131 ->
  0.5132, tables, charts and grounding unchanged on every page. opendataloader-bench is byte for
  byte, none of its documents tagged. DocuShell's made-up resume sets, from raw Markdown: all jobs
  right 67% -> 100% (main) and 75% -> 100% (holdout).

### A scanned page keeps a word read past its line's end, and its columns are no table (decision #125)

- **A recognized word whose box encloses nothing keeps its text.** A word the recognizer read in the
  padding past a short line's end — a lone `−`, `in Data` — came back with no width, and the whole
  document was refused. It now keeps its text and reports no box (`not_reported_by_reader`), as a
  drawn run without an advance does: five ParseBench documents are read that were refused.
- **On a page of recognized text, row order is no evidence of a table.** `whitespace-tracks-v16`
  takes a grid the content stream wrote row by row for a table, and a recognizer writes every page row
  by row, so three columns of a scanned newsletter read as a table of their lines. There a grid now
  stands on three rows and three columns or more with no column of running text, and no column of
  numbers is asked, so a scanned list of names and marks is still a table.
- ParseBench with `--ocr`: overall 54.49 -> 54.63, 108th -> 107th of 157; layout 0.6282 -> 0.6312,
  content 0.7524 -> 0.7546, formatting 0.5261 -> 0.5275, tables and charts unchanged on every page.
  A born-digital page takes neither change.

### ParseBench grounds image files from `extract` (decision #124)

- **The ParseBench adapter grounds an image file** from `extract`'s own output where `ground` refuses
  it — Ethos's `ethos.grounding.v1` admits no image media type: each text run with a measured box, and
  its layout unit, stands in for the element `ground` would make. Layout 0.6004 -> 0.6282, 31 pages up
  and none down; overall 53.94 -> 54.49, 109th -> 108th of 157. The engine is unchanged.

### ParseBench runs with an assist lane outside the engine (decision #123)

- **`ETHOS_BENCH_ASSIST=<answers.json>`** puts LightOnOCR-3-0.8B's reading of a page into the Markdown
  the ParseBench adapter scores: its table and chart blocks after the engine's Markdown, or its whole
  page where the engine's Markdown holds under 30% of the words it reads. Results are reported as
  "ethos-parser + assist (LightOnOCR-3-0.8B)", beside the engine's own: overall 53.94 -> 71.07, 109th
  -> 35th of 157 on ParseBench's leaderboard; charts 17.26 -> 65.53, tables 64.54 -> 86.36, content
  75.24 -> 83.94, formatting 52.61 -> 59.50, grounding unchanged. The engine and its artifacts are
  unchanged; what the model wrote is not evidence.
- `docs/measurements/parsebench/lightonocr_answers.py` stores the model's answers: Ghostscript renders
  each page as ParseBench's own LightOnOCR-3 pipeline does, and mlx-vlm on Apple silicon, or
  Transformers elsewhere, reads it with greedy decoding. The adapter's README holds the recipe.

### ParseBench runs reuse the score of an unchanged output (decision #121)

- **`ETHOS_BENCH_LEDGER=<dir>`** makes the ParseBench adapter store each result under the SHA-256 of
  what ParseBench's scorer receives, and reuse it for an example whose inputs repeat. The scores are
  the same, checked against fresh scoring (0 of 2,553 apart), and an `--ocr` run with a few pages
  changed scores in 38 s instead of 298. A held-out split was measured too, and not built: at this
  benchmark's size it could not tell a typical decision from chance.
- The adapter's README pins ParseBench at `1f5b37a`, where its numbers were measured, and states a
  full run's time as measured, about eight minutes.

### A scanned page and an image file are read, and say so: OCR, v3 (decision #120)

`extract --ocr` and `markdown --source --ocr` read text no text layer carries. Without the flag
nothing changes but the profile hash: the default profile gained a field, `recognizer`, set to
`not_pinned`, so its `profile_sha256` moved, and every artifact's with it, as every release's does.

- **A page that shows no text and places exactly one image is read by a recognizer**, and each
  word it reads is a `text_run` of derivation `recognized`, under the OCR profile, whose
  `profile_sha256` differs from the default's. The trigger is a reason code, never a score. A page
  that needs OCR and is not read — several images, an inline image, a placement that is not
  axis-aligned, a filter or colour space the recognizer does not decode, an image a mask shapes —
  is counted under `scanned-page-not-recognized` with its reason. Nothing recognized is merged
  with drawn text: the seal refuses a page holding both, so contract §6's placement rule is
  mechanical.
- **A PNG or JPEG file is a one-page document**, its page the file's own pixel grid, one pixel to
  one point, declared under `image-resolution-not-read`; the source is the file. Without `--ocr`
  an image file is refused by name, with the flag that reads it. `ground` refuses it by name:
  `ethos.grounding.v1` admits PDF and the office sources only (decision #16).
- **The recognizer is `ethos-parser-ocr`**, a separate binary in `ocr/`, on Rust 1.98.0 while the
  engine stays on 1.88: PP-OCRv5 mobile (detection and English recognition, 12.7 MB of models,
  Apache-2.0, built into the binary) on rten 0.26. Its output is the same bytes on every supported
  CPU: rten's sums are made order-fixed in a vendored `rten-vecmath`, and Linux x86-64 and arm64,
  Windows x86-64 with AVX-512 and macOS arm64 and x86-64 answer identically, at one thread and at
  the default. An x86-64 CPU without AVX2 and FMA is refused by name. The engine finds it beside
  its own executable or at `ETHOS_PARSER_OCR`; without it `--ocr` fails by name and never falls
  back to an artifact read without it. No confidence is written.
- **On the wire:** the locator variant `recognized` (the run's place on its page, the image object
  it was read from, the word's corners in the image's pixels); the profile's `recognizer`; the
  source media types `image/png` and `image/jpeg`; five limitation codes,
  `scanned-page-not-recognized`, `recognized-words-outside-visible-box`,
  `recognized-text-orientation-not-corrected` and `recognized-text-has-no-font`, and
  `image-resolution-not-read`. In the library: `extract_recognized`, `extract_image`,
  `image_media_type`, the `Recognize` trait and the protocol's types.
- **Measured.** ParseBench with `--ocr`: 52.10 -> 53.94 overall, 75 pages up and none down
  (content faithfulness 0.6750 -> 0.7524). Without the flag, the eight gate documents and
  opendataloader-bench's 200 extract byte-identical but the profile hash; with it, the same 208
  hold the same nodes. About 1.9 s and 1.35 GB peak per 200-dpi page on an Apple M4 Pro.
- **Not read yet:** composite pages, pages that need a renderer, CCITT, JBIG2 and JPEG 2000
  images, photos, text turned within an image. OCR moves ahead of assist, so it is v3 and assist
  v4. `ci/gate.sh` gains a tenth step, `ci/ocr.sh`, and CI an `ocr-platforms` job that runs the
  recognizer's byte-identity fixtures on five runners.

### A footnote mark set against its label joins its line, an amount that opens with its sign opens its cell, and small numbers beside amounts key a table (decision #119)

Folded into `whitespace-tracks-v16`, which no release carries yet, so no rule id and no
`profile_sha256` moves.

- **A mark set against the text before it is a superscript, raised up to three fifths of an em.**
  The whitespace rule joins a line set smaller than the line below it, its baseline less than half
  that line's em above, to that line: a footnote mark or an ordinal's letters. A filing raises the
  `1` of `Comp sales¹` a little over half an em, and on a line of its own the mark sat off every
  track and ended the table above its row. Such a line now joins where it stands less than three
  fifths of an em above and each of its runs starts within a quarter em of where another run of
  either line ends; a chart's labels set just above another line, against no text, stay lines of
  their own.
- **An amount that opens with its sign after a figure opens its own cell**, as a sign set alone
  does since #116: in a line that sets its signs before its figures, `$134,803` set as one run
  within an em after `95,685` is the next column's amount, where the two were one cell and the
  table a column short.
- **Small numbers beside a column of numbers key a table.** Two columns whose first holds nothing
  but list labels — `1`, `2`, … — are a list, not a table; where the second holds nothing but
  numbers, ages beside their premiums, they are a table of values. A list's items are words.
- **Why this**: told "Fresh table census", the census of tables ParseBench's ground truth holds
  that we read as text — found by no rule (25 tables, 0.53 overall points on `6be3031`) or cut off
  after their first rows (25, 0.48) — found these three among them. Of the fixes measured, the
  owner chose this one with #117 and #118.
- **Measured** on ParseBench, alone on `6be3031`: tables 0.6224 -> 0.6258, 8 pages up and none
  down — `SERFF_TX_random_pages 1` p1124 0 -> 0.49, two tables of ages and premiums,
  `BXP.2008` p112 0 -> 0.40, every amount in its cell, `SERFF_CA_random_pages 1` p1201 0.67 -> 0.98
  and p2884 0.52 -> 0.75, `walmart-earnings-release-fy24-q4` p4 0.33 -> 0.52 and p13 0.38 -> 0.44.
  Charts, content faithfulness, semantic formatting and visual grounding unchanged on every page;
  overall 51.49 -> 51.56. opendataloader-bench's 200 Markdown files byte-identical, 0.7999. The
  fabrication check holds: 0 of 1,537 cells hold text that is not their runs'. The gate documents'
  556 tables, read with their trees stripped, are unchanged, and one is new: `irs-fw9` p5's table
  of account types and whose name and number to give, whose owners' footnote marks now join their
  rows — its first row the last line of an item that begins above it. As tagged, `irs-fw9` reads
  as before: the whitespace rule runs only where a document declares no structure.
- **Not built**: a table set in one column of a two-column page, where no gutter stands clear over
  the whole page; a run holding two columns' text, which needs runs split; cells of words set
  closer than an em, which need cutting at word gaps.

### A header set above a section's label, or naming few columns over its last line, heads the table (decision #118)

Folded into `whitespace-tracks-v16`, which no release carries yet, so no rule id and no
`profile_sha256` moves.

- **A header naming few columns is its last line's upper lines.** The whitespace rule takes the
  band of lines above a table's first row as its header where the band names more than half the
  table's columns, and since `-v13` reads a first row that looks like a header's last line as that
  header's. A band naming fewer — `March 31,` over `2025`, the other columns' names on the first
  row alone — headed nothing. Now, where a line of the band holds two cells or more and the first
  row reads as the header's last line, the band joins it however few columns it names; a band of
  one cell to a line is a title's or a caption's, and heads nothing.
- **A header over a section's label heads the table.** A statement sets `Revenues` and `(In
  millions)` between its columns' names and its first row of figures: the band stopped at the
  note, or took the label alone, and a label as long as a line of prose ended it at once (`-v11`).
  Now, where the band names half the columns or fewer, the table holds a column of numbers and its
  first row reads as no header's line, the lines of one cell just above that row — a section's
  label on the first column, at any length, or a units note on none — are passed over to a band
  above them that names more than half the columns and holds no number but a year. That band heads
  the table; the labels are a row under it, its other cells empty, and a units note heads none and
  stays out of the table. **This reverses `-v11`'s reading** of a long cell alone on its line under
  a header, which ended the band and left the table without one.
- **Why this**: told "Fresh table census", the census of tables whose header we left above them
  (88 tables, 1.05 overall points on `6be3031`) found these two shapes among them. Of the fixes
  measured, the owner chose this one with #117 and #119.
- **Measured** on ParseBench, alone on `6be3031`: tables 0.6224 -> 0.6313, 25 pages up and 3 down —
  `METLIFE-10Q-20240205 unrestricted` p16 0.45 -> 0.90, `NEE.2011` p47 0.44 -> 0.88,
  `SERFF_TX_random_pages 1` p1220 0.66 -> 1.00, `Apple 10-k` p30 0.69 -> 1.00, `FBLB-134215544`
  p114 0.47 -> 0.80, `Goldman Sachs 10-k` p94 0.30 -> 0.61; down by under 0.004 each,
  `FBLB-134215544` p63, whose side-by-side panels' titles stack into one header,
  `blackrock-funds-i-icav-annual-report-2022` p42 and `synthetic_duplicate_tables` p1. The upper
  lines alone move tables to 0.6270. Charts, content faithfulness, semantic formatting and visual
  grounding unchanged on every page; overall 51.49 -> 51.67. opendataloader-bench's 200 Markdown
  files byte-identical, 0.7999. The fabrication check holds; the gate documents' 556 tables
  unchanged.
- **Not built**: header words set less than an em apart, read as one cell over two columns; a
  title over a two-column table read as its header; and a band's heads set over pairs of columns,
  which this stacks into one column of each pair where they should span both.

### A ruled row holding rows the page did not rule refuses the page's grid, and a figure under a figure opens a row (decision #117)

Folded into `ruled-rects-v14` and `whitespace-tracks-v16`, which no release carries yet, so no rule
id and no `profile_sha256` moves.

- **A ruled row holding rows the page did not rule refuses the page's grid.** The ruled rule reads a
  page's rectangles as one lattice first, and each group of them that touch only where that is
  refused. A group's grid already stood not where a ruled row holds, in every one of its cells
  holding text, three lines or more on baselines its neighbours share — rows the page left unruled,
  which the grid reads as one. The page's own lattice was never asked: a filing that boxes only a
  table's header and its body read the body as one cell per column, every code and factor in it run
  together, and a frame drawn round a page of prose read as a grid of its paragraphs. Now the page's
  lattice is refused so too — its first row spared where a row under it holds text, since a header's
  names wrap onto shared baselines — and the page is read group by group: a grid a group draws on
  its own stands, and the text under no grid is left to the rules after this one, which read its
  rows. Where no group's grid stands the page records the refusal, `rows the page did not rule`; a
  refused grid takes no table id.
- **A figure set under a figure opens a row.** The whitespace rule reads a line with no cell in a
  table's first column as the wrap of the row above, unless it sits a row and a half's pitch or
  more below that row's first line. A statement that sets its stub once over a group of rows —
  `Other current liabilities` over `Other non-current liabilities`, an amount beside each — read
  the group's later lines into its first row: `$ 1,579 10,911` one cell. A line of two cells or
  more that sets a number, not a year, under a number of the row above now opens a row of its own.
- **Why this**: told "Fresh table census", the census of tables whose rows or columns we cut
  differently from ParseBench's ground truth (77 tables, 0.73 overall points on `6be3031`) found
  among them ruled cells holding rows the page did not rule and rows of figures read as the wrap
  of the row above. Of the fixes measured, the owner chose this one with #118 and #119.
- **Measured** on ParseBench, alone on `6be3031`, with the shipped build: tables 0.6224 -> 0.6326,
  24 pages up and 5 down — `SERFF_CA_random_pages 1` p46 0.01 -> 1.00, seven panels of class codes
  and factors read cell by cell, `SERFF_TX_random_pages 1` p650 0.03 -> 0.83,
  `SERFF_CA_random_pages 1` p106 0.00 -> 0.66 and p168 0.20 -> 0.85, `synthetic_invoice` p2 0.01
  -> 0.35, `blackrock-funds-i-icav-annual-report-2022` p25 0.64 -> 0.98; down, `Apple 10-k` p45
  0.74 -> 0.66, whose rows the figure rule splits and whose label set 3.2 ems below them then breaks
  the steady pitch, so the table reads as two, and four pages by 0.03 or less. Visual grounding
  0.5915 -> 0.5987, 7 pages up and 2 down: frames round prose are no longer tables
  (`Apple_Environmental_Progress_Report_2024` p97 0.08 -> 0.92, its own table now read from the
  grid its group draws; `signify-annual-report-2021` p22 0.06 -> 0.83; two `solvay` pages 0.23 ->
  0.93 and 0.21 -> 0.82), and on `llama` p6 and p7 (0.83 -> 0.75, 0.90 -> 0.80) the figure rule
  splits a table's rows, which then read as text and a smaller table. The figure rule alone moves
  tables 0.6224 -> 0.6255 and every one of those downs. Charts, content faithfulness and semantic
  formatting unchanged on every page; overall 51.49 -> 51.84. opendataloader-bench 0.7999 -> 0.8004,
  one document up, its `Total` row read as its own; no table on a document without one, and 0 of
  1,544 cells hold text that is not their runs'. The gate documents' 556 tables, read with their
  trees stripped, are unchanged.
- **Not built**: a ruled cell holding two unruled lines rather than three, which would need a ruled
  row split at its shared baselines; a `$` drawn in a ruled cell of its own, a column of its own
  until it joins its amount across the drawn edge; and a lattice keeping column lines no cell uses.

### A currency sign set alone after a figure opens the next amount's cell (decision #116)

Folded into `whitespace-tracks-v16`, which no release carries yet, so no rule id and no
`profile_sha256` moves.

- **A sign set alone after a figure is the next amount's.** The whitespace rule splits a line into
  cells at gaps wider than an em and joins a sign set alone to the cell after it. A statement set in
  close columns sets the next column's `$` within an em of the last figure, and the figure took it:
  `(692) $` read as one cell and `1,105` came without its sign, and a row so read no longer fit its
  columns, so the table ended there. In a line that sets its signs before its figures — its first
  sign or figure a sign — a sign set alone within an em after a figure, a percentage or a closing
  parenthesis now opens the next cell and joins the amount after it. A line that sets its signs
  after its figures, `692 €`, reads as before, and a sign after a word, `US $`, stays with it.
- **Why this**: told "tables cut apart or run together", the census of tables ParseBench's ground
  truth holds as one and we read as several (52 tables, 0.87 overall points on `f27bfe8`) found
  among them rows whose next column's sign had joined the figure before it. Of the fixes measured,
  the owner chose this one and the side-by-side cut (decision #115).
- **Measured** on ParseBench, after #115: tables 0.6188 -> 0.6224, 19 pages up and 1 down —
  `Goldman Sachs 10-k` p74 0.58 -> 0.87, its four tables read as one, `USPS 10-k` p36 0.62 ->
  0.90, `Apple 10-k` p50 0.78 -> 0.96, p25 0.85 -> 0.98 and p26 0.87 -> 1.00, `Coca Cola 10-k`
  p107 0.74 -> 0.88; down, `Goldman Sachs 10-k` p94 0.307 -> 0.301, whose labels set each glyph as a
  run of its own, so the `1` of `CET1` read as its line's first figure and three rows kept their
  cells, while `Total capital`, read anew, no longer fit their columns and opened a table of its
  own. Charts, content faithfulness, semantic formatting and visual grounding unchanged on every
  page; overall 51.42 -> 51.49. opendataloader-bench's 200 Markdown files byte-identical, 0.7999.
  The fabrication check holds: 0 of 1,537 cells hold text that is not their runs'. The gate
  documents' 556 tables, read with their trees stripped, are unchanged.
- **Not built**: reading a line's first figure from its cells rather than its runs, which would read
  the rows whose labels hold a digit set as a glyph of its own (`Goldman Sachs 10-k` p94's three).

### Two tables drawn side by side are two tables, and a line of years heads the table under it (decision #115)

Folded into `whitespace-tracks-v16`, which no release carries yet, so no rule id and no
`profile_sha256` moves.

- **Two tables drawn side by side are each read on their own, though they stood as one.** A filing
  that boxes two schedules side by side, and writes each row across both, read to the whitespace
  rule as one table of both their columns. Where the page's horizontal ink — its stroked rules, and
  the top and bottom of each rectangle it paints in a colour of its own — ends in the gap between
  two columns and starts in it again, each side's spanning that side's columns, closing its last
  row and standing an em or more above it, and none crosses the gap from an em above the first row
  down, the table is now cut at the gap and each side read on its own, down to the last line the
  two stood on. Inside the rows the two stood as, a side is asked no row order of its own: the
  table they stood as had it, or the grid's waiver. A rule drawn cell by cell is one rule; a column
  group's heading boxed over rows it does not close cuts nothing, and a bar over both tables'
  titles is neither's.
- **A line of years set off below rows of data heads the table under it.** A statement stacks one
  table per period, each headed by its years, and the second's heads, a row and a half's pitch or
  more below the first's last row, joined it as a sparse row, its rows with them. Two cells or
  more, each a year, so set under rows holding a figure, now end the table, and the rows under
  them are read as a table headed by them.
- **Why these**: told "tables cut apart or run together", the census of the two largest classes
  left in ParseBench's tables — one table cut into several of ours (52 tables, 0.87 overall points
  on today's code) and two tables run together into one (85 tables, 0.62) — found the second's
  cause in this rule: it builds its lines across the whole page and never reads drawn ink, and its
  one cut between tables side by side ran only where the table did not stand. 19 of the 85 were no
  merge at all. The scorer splits a run-together pair itself only on a page it flags, where our
  header repeats with a period that divides the columns, and none of these is one. Of the fixes
  measured, the owner chose this one and the currency sign's (decision #116).
- **Measured** on ParseBench: tables 0.6141 -> 0.6188, 8 pages up and 1 down — `FBLB-134215544`
  p113 0.26 -> 0.76, p15 0.27 -> 0.70 and p14 0.21 -> 0.62, `Apple 10-k` p51 0.22 -> 0.65,
  `SERFF_TX_random_pages 1` p1057 0.33 -> 0.58; down, `SERFF_TX_random_pages 1` p173 0.47 -> 0.45,
  one table its page draws as two boxes, read now as the two; visual grounding 0.5912 -> 0.5915;
  charts, content faithfulness and semantic formatting unchanged on every page; overall 51.32 ->
  51.42. opendataloader-bench's 200 Markdown files byte-identical, 0.7999. The fabrication check
  holds: 0 of 1,537 cells hold text that is not their runs', and no whitespace-rule table stands on
  a document without one. The gate documents' 556 tables, read with their trees stripped, are
  unchanged.
- **Not built**: two tables side by side with only whitespace between them (0.09 points), which
  needs a call on what may part a table the page does not divide; tables stacked under a section
  label alone (0.05); and two boxes side by side read by the ruled rule as one grid of giant cells
  (0.05).

### A rule drawn in pieces at a thick rule crossing it is one line (decision #114)

Folded into `ruled-rects-v14`, which no release carries yet, so no rule id and no `profile_sha256`
moves.

- **A rule drawn in pieces that stop at the edges of a thick rule crossing it is one line, in a
  group's grid.** Some tables draw a column rule about two points thick and stop each row's rule at
  its edges. A lattice line is folded from its first edge, so the thick rule's two edges stood as
  two lines a rule's width apart: the column between them held nothing, and the grid was dropped
  for it, or refused for the pieces' joint just past a band's end. Edges each within a point and a
  half of the next, spread wider than that and no wider than three points, are now one line at
  their middle where the grid is a group's. A run within a point and a half keeps its line where
  it was, and the page's lattice, read whole without the tests a group's grid must pass, joins
  nothing.
- **A grid so joined stands on its lines alone**, never on every face being covered: joined, the
  slivers between a page's panels no longer keep the panels from covering every face. And each
  band of a grid read through its merged cells is asked only of the ink within it.
- **Why this piece**: told "Drawn-grid refusals", the census of the drawn tables ParseBench refuses
  or misreads — 82 tables, 1.64 overall points on 0.65.0's code — found its largest class, "a line
  not traced end to end", misnamed: that is the page's lattice refusing, and the table is lost
  later, read group by group, for a dozen reasons. This one is a misreading, mended with nothing
  supplied. Of four fixes measured, the owner chose this one.
- **Measured** on ParseBench: tables 0.6086 -> 0.6141, 8 pages up and none down —
  `SERFF_CA_random_pages 1` p96 and p995 0 -> 1.00, `SERFF_TX_random_pages 1` p847 0.50 -> 0.95,
  `BRWS-134565917` p1420 0.72 -> 0.97, and four pages whose tables lose a sliver row of empty
  cells; charts, content faithfulness, semantic formatting and visual grounding unchanged on every
  page; overall 51.21 -> 51.32. opendataloader-bench's 200 Markdown files are byte-identical,
  0.7999. The fabrication check holds: 0 of 1,537 cells hold text that is not their runs', and no
  whitespace-rule table stands on a document without one. The gate documents read with their trees
  stripped gain 15 tables, `nist-sp-800-218`'s practices table on each of the 15 pages it runs
  over, 72 rows in all as its tagged original declares, and read `nist-sp-800-161r1`'s withdrawal
  notice as the one 19 x 2 table its tagged original declares, where two of its blocks were two
  tables; read with their trees, every one is byte-identical.

### A header cell set over several columns heads them all (decision #112)

Rule id `whitespace-tracks-v16`; `profile_sha256` moves.

- **A column group's head is a cell spanning the columns it heads.** Over a header the band made,
  or a first row that reads as a header's line, a cell of the header's lines, or of the lines just
  above it, centred over the header's names on two columns or more now heads them. The table gains a
  first row of such heads, each spanning its columns, every other column an empty cell. The band had
  stacked such a cell on its nearest column, so `Non-Tobacco` over `Female | Male` read as one column
  `Female Non-Tobacco` beside `Male`; or a line of them stopped the band and stood outside the table.
- **A head takes the widest run of columns centred on it**, of the columns whose names lie nearer its
  middle than any other cell's of its line; the stub's heading on that line takes none of them. A
  cell centred on one column's name, or flush with it, is that column's line; a cell alone on its
  line and centred on the whole table is its title; the stub's column is never a group's.
- **One level.** A head over part of what a head below it heads is none, and a line above the header
  gives a head of every cell or none. A head set on two lines over the same columns is one head, so
  `2.7% Simple Inflation` over `Benefit Period` is one cell, as the ground truth's two flatten.
- **What a 0.65.0 consumer sees.** On ParseBench's documents 48 tables gain a group row, 40 of them
  on table pages; on opendataloader-bench two do, the tables of `01030000000046` and `-047`, and on
  the gate documents none; elsewhere their artifacts are unchanged by this rule but for its id and
  `profile_sha256`. Such a table has one more row, its first, and
  cells whose `colspan` is two or more, which this rule never wrote before. The HTML projection writes
  that row and the header row under it as the table's header (decision #99); Markdown, which cannot
  carry a span, writes each head in its first column and counts the rest under
  `gfm-span-slots-unrepresentable-v1`.
- **Measured** on top of decision #113, on ParseBench: tables 0.5965 -> 0.6086, 28 pages up and 1
  down (`VRSK.2018` p141 0.480 -> 0.478, a table whose header lines and first figures the band had
  already mixed); charts, content faithfulness, semantic formatting and visual grounding unchanged on
  every page; overall 50.97 -> 51.21. The largest rises: `SERFF_CA_random_pages 1` p2104 0.54 ->
  0.99, `SERFF_TX_random_pages 1` p43 0.55 -> 1.00 and p865 0.55 -> 0.99, `JNPR.2018` p212 0.59 ->
  0.99, each a group row over a body unchanged cell for cell; and `JNPR.2017.page_127`, the striped
  table #113 reads whole, 0.68 -> 0.82. Alone on 0.65.0's code: tables 0.5875 -> 0.5993, 27 pages
  up and the same one down, overall 50.79 -> 51.02. On opendataloader-bench the two tables #113 made
  readable, on `01030000000046` and `-047`, gain the group row their ground truth has, two heads over
  two columns each, though each head reads only its last line (`result on 7 March`, `29 April`):
  NID 0.8440 -> 0.8473 and 0.7796 -> 0.7858, TEDS 0.8962 -> 0.8961 and 0.7374 -> 0.7304, because
  Markdown, which the benchmark scores, cannot carry the span. Overall 0.7999, unchanged; the
  fabrication check (0 of 1,537 cells) and the gate documents' 542 tables are unchanged.
- **Not built**: a second group row, for a head over several heads (`Premium from CLM Division` over
  two groups of four columns); a header left above the table, which the band still stops short of for
  scattered reasons; column names set closer than an em, read as one cell.

### A table drawn only in part is no ruled grid, and rules a fill outlines are read (decision #113)

Rule id `ruled-rects-v14`; `profile_sha256` moves.

- **A ruled grid inside which text no cell holds is set, in two of its columns or more, is
  refused.** A table striped in alternate rows fills every other row cell by cell, and the ruled
  rule read the rows between as the whitespace between drawn cells: the grid was the painted rows,
  and the rest of the table was prose. Two tables set one under another on the same columns, a
  header between them, were one grid the same way. Such a grid is now refused, the page is read
  group by group, and the text is left to the rules after this one: on the five
  opendataloader-bench documents it refuses, the whitespace rule or the stroke-ruled rule then
  reads the table with the rows between. `ruled-table-candidate-refused` names the refusal: `text
  set inside a grid in rows it did not draw`.
- **A rule a fill outlines as a polygon is the rectangle it outlines.** Some producers draw a
  table's rules as filled outlines: each rule a polygon of four corners with bevelled ends, and the
  frame one path of ten points, a rectangle and another inside it. The rectangle capture read
  neither, so such a table had no ruled grid. A rule with bevelled ends, at most three points
  thick, is now its box, and a frame at most three points deep its four sides. Only the ruled rule
  reads them, so charts and figures read what they read before.
- **Why this piece**: the census of opendataloader-bench's 42 table documents ranked the two third
  and sixth by the table score they lost, 2.47 and 1.43 points, and both low in risk: the first a
  narrowing, the second a shape 3 of its 200 documents draw, every one of them a table. The owner
  chose them together.
- **Measured** on ParseBench: tables 0.5875 -> 0.5965, 7 pages up and none down — tables set one
  under another on the same columns, read as one grid, now read apart with their headers, and a
  striped table's unpainted rows read with it; visual grounding 0.5911 -> 0.5912, one page up and
  one down; charts, content faithfulness and semantic formatting unchanged on every page; overall
  50.79 -> 50.97. opendataloader-bench 0.7910 -> 0.7999: TEDS 0.5827 -> 0.6633, NID 0.8875 ->
  0.8914, MHS 0.5894 -> 0.5902, eight documents up and none down. The fabrication check holds: 0
  of 1,527 cells hold text that is not their runs', and no whitespace-rule table stands on a
  document without one. The gate documents' 542 tables are unchanged. Each part alone: the refusal
  0.7971 and ParseBench 50.97; the outlined rules 0.7938, ParseBench unchanged on every page.
- **Trade**: one visual-grounding page falls, `938c3dc8…` p19 0.33 -> 0.32. Its table's painted
  rows had read with their header and lost the unpainted row between them; the whitespace rule now
  reads the last two rows, and the header and that row are text.

---

## [0.65.0] — a paragraph reads as one block, and text painted twice is written once

**A MINOR, because readers and both projections changed.** Eight commits since the `v0.64.0` tag
`81bc69b`, decisions #109 to #111. ParseBench overall moves 50.67 -> **50.79**, still 2nd when placed among
the nine open-source local parsers on its leaderboard: visual grounding 0.5859 -> 0.5911, content faithfulness
0.6746 -> 0.6750, semantic formatting 0.5127 -> 0.5131, tables and charts unchanged on every page.
opendataloader-bench stays **0.791**, unchanged to four decimals, with four documents a little up on
reading order and none down. What changed, by entry below:

- **Paragraphs** read as one block in Markdown and HTML, keeping their line breaks, where no
  marked-content group joins their lines; every body line was a block of its own. Layout units are cut first, so columns and first-line indents still
  part them.
- **A run painted over a copy of itself** is written once and counted. The representation keeps every
  copy.
- **Two small readings:** a stream's indirect `/Filter` and `/DecodeParms` are read through their
  references, and a run with no reach goes on along its line from a space it ends with.

**What a 0.64.0 consumer sees.** Markdown and HTML bytes change under `markdown-blocks-v13` and
`html-blocks-v13`: Markdown differs on 58 of opendataloader-bench's 200 documents. `layout_unit`
values in a representation move under `line-units-v6`. `profile_sha256` moves, as it does every
version; no schema version moves. Both projections' `coverage.dropped` can carry one new code,
`overprinted-run-dropped-v1`, so a consumer validating those codes against a closed list must add it. A document whose page content sits
under an indirect `/Filter` now reads where it was refused.

**The trades, measured on ParseBench.** Paragraphs: 29 content pages fall by at most 0.0085, each on
the rule against unexpected sentences with no rule on words moving, and 9 grounding pages fall by at
most 0.0345. Overprinted runs: `text_multilang__bengali` formatting falls 0.83 -> 0.72 because its
title rules name only the first line of a two-line title, though the page now reads each title once,
whole; and `markdown` and `html` take about 6% longer on the largest gate document, 1.8 million
runs, almost all of one glyph. Word runs: `text_ocr__ups` falls 0.0014 as a line that was two blocks reads whole.

### A paragraph's lines are one block (decision #109)

Rule ids `markdown-blocks-v13`, `html-blocks-v13` and `line-units-v6`; `profile_sha256` moves.

- **Plain body lines of one layout unit are one block, keeping their line breaks,** where no
  marked-content group joins them. Markdown and
  HTML wrote every body line as a block of its own, in every language. The lines now stay lines
  inside one block, as a label's have since decision #65, so a list set without markers still reads
  a line at a time. A bold line keeps its own block, where a title reads as one, and so does a
  heading. Each join is counted under `layout-unit-line-joins-v1`, and each break is `syntax`.
- **A word its line broke closes up inside the block**, and the block goes on from the tail, in the
  tail's unit. The removed hyphen is counted under `hyphenation-rejoin-dropped-v1`, as before.
- **A column the reading order read is a column.** A gutter narrower than the line's height parted
  no pieces, so a line ran across every column it shared a baseline with. Where the reading order
  went back left between two runs of a line, any gap between them now parts them.
- **A line of ideographs or kana has a first word.** It had none, so no break in it could be read
  as its author's. Hangul is left out, since Korean wraps at its spaces.
- **A paragraph opens at its indent.** A body line set in by half its height, where the next line
  returns to the left edge of the line above, opens a unit. A hanging indent's next line stays in,
  so its lines stay together.
- **Why units are cut first**: joining units as they stood made a newspaper worse, because a scorer
  can merge fragments and cannot split a merged block.
- **Measured** on ParseBench: visual grounding 0.5859 -> 0.5911, 32 pages up and 9 down by at most
  0.0345; content faithfulness 0.6746 -> 0.6747, 5 up and 29 down by at most 0.0085, each on the
  rule against unexpected sentences with no rule on words moving; tables, charts and semantic
  formatting unchanged on every page; overall 50.67 -> 50.77. On opendataloader-bench four documents
  up on reading order and none down, tables and headings unchanged on every document. The fabrication
  check (0 of 1,307 cells) and the gate documents' 542 tables are unchanged.

### A run painted over what the page already painted is written once (decision #110)

Folded into `markdown-blocks-v13` and `html-blocks-v13`, which no release carries, so no further
rule id and no further `profile_sha256` moves. A new census bucket, `overprinted-run-dropped-v1`,
counts what is left out; the representation keeps every copy.

- **A run is left out where what is already painted across its own extent is the run.** The
  characters already painted there, in the same font at the same size and within an eighth of a
  glyph of its baseline, are its own characters in order, however the two paintings cut their runs,
  and the first painting stands. A table's runs are left to its cells.
- **A run's extent ends where the next run on its baseline starts.** A font's stated advance can run
  past the next glyph: `l` advances 490 and the next stands 240 on, and `THA` reaches past the `T`
  after it. A step under a third of the advance is not the next glyph but a copy.
- **A lone character counts only beside another copy.** A letter of unrelated text set over this
  text can land on its twin by chance. A page repainted letter by letter still reads once.
- **Why this piece**: told "Stacked text", a headline read `Mthimkhulu hails`, `Mthimkhulu hails
  Ovambanderu for`, `Ovambanderu for preserving culture`, `preserving culture`, and a crash report
  read its whole narrative twice. Two earlier builds scored as well and were wrong: whole runs read
  against the last 64 of their text left `crash` reading `A A A` with its score up, and characters
  read against a place took the second `l` of `celle`. Reading the pages that moved showed both.
- **Measured** on ParseBench: content faithfulness 0.6747 -> 0.6751, 10 pages up and none down;
  semantic formatting 0.5127 -> 0.5131, `text_multicolumns__newspage` 0.68 -> 0.97 and
  `text_multilang__bengali` 0.83 -> 0.72, whose title rules name only the first line of a two-line
  title and passed because the stray copy left that line alone; the page now reads each title once,
  whole. Tables, charts and visual grounding unchanged on every page; overall 50.77 -> 50.79.
  opendataloader-bench, the fabrication check and the gate documents' 542 tables unchanged.
- **Cost**: `markdown` and `html` take about 6% longer on the largest gate document, 1.8 million
  runs, almost all of one glyph. `extract` is untouched.

### Two small readings: indirect stream filters, and word runs with no reach (decision #111)

Folded into `markdown-blocks-v13` and `html-blocks-v13`, which no release carries, so no further rule
id and no further `profile_sha256` moves.

- **A stream's `/Filter` and `/DecodeParms` may be indirect objects.** `lopdf` reads neither through a
  reference: a page's content under an indirect `/Filter` was refused, a CMap under one stayed
  compressed, and a `/DecodeParms` read as no parameters, so a predictor stayed on a stream's bytes
  unnoticed. Both are now written into the stream's dictionary when a document opens. Only what a
  filter can be is copied, names and keys of 32 bytes and arrays and dictionaries of 8 entries, since
  a referent is copied onto every stream naming it and a large one named by many would run the
  process out of memory. Anything else stays as written, and is refused where it is read.
- **A run with no reach goes on along its line from a space it ends with.** A font without widths
  gives a run no reach, so a page set in word runs (`Annual `, `Report `) was a block a word. The
  only run of a font and size has a width and no measure, so no reach either, and goes on the same
  way. A run ending in no space stays apart, so no space is invented inside a word cut into
  fragments.
- **Measured** on ParseBench: content faithfulness 0.6751 -> 0.6750, `text_ocr__ups` down 0.0014 as a
  line that was two blocks reads whole; everything else unchanged on every page; overall unchanged at
  50.79. opendataloader-bench, the fabrication check and the gate documents' 542 tables unchanged.

---

## [0.64.0] — a model reads a document over MCP, and charts, tables and headings are read from the page

**A MINOR, because readers, both projections, the MCP server and the profile changed.** 109 commits
since the `v0.63.0` tag `8cc8b67`, decisions #36 to #108. On ParseBench the engine moved from 20.01
at its first full run (2026-10-03, `05f0d17`) to **50.67**, 2nd of the ten open-source local parsers
on its leaderboard; on opendataloader-bench it scores **0.791** — reading order 0.888, tables 0.583,
headings 0.589. The README's new Benchmarks section shows both, ranked. What changed, by entry below:

- **MCP** gains `markdown`, so a model can read a document.
- **Tables** from the whitespace across their rows, from ruled grids whether stroked or filled,
  and from the numbers bar, line and pie charts print: eight named rules, with fabrication 0 on the
  twelve-document labelled set.
- **Text** carries bold, italic, superscripts and subscripts; headings get levels; lines join into
  layout units, with running heads and folios marked; the paths a page paints read as figures.
- **Reading**: a Form XObject's text and images are its page's; CJK fonts read through Adobe's CID
  tables; right-to-left lines read right to left.

**MCP: a model reads a document.** MCP gains a fifth tool, `markdown`. It
takes a source document's `path` — what `markdown --source` takes — or a representation, and
replies with a count of what the projection leaves out, then the text the `markdown` command
prints. Until now a model behind MCP could not read a document: every tool put counts in `content`
and its artifact in `structuredContent`, and Claude Code forwards `structuredContent` to the model
in place of `content` text, so a projection sent as an artifact would reach the model as the
artifact — its anchor map 3.7× to 25× the text on the gate documents.

**The wire changes a 0.63.0 host sees:**

- **`tools/list` advertises five tools**, `markdown` last. Its arguments are `path` and
  `representation`, exactly one of them, and neither names a coordinate.
- **Its reply carries no `structuredContent`.** `content` is a summary — bytes of Markdown, source
  characters projected and not, each census bucket and structural erasure by its own code — then
  the text, left out when there is none.
- **Nothing else.** No artifact, rule id, schema version or profile field moves, and the other four
  tools reply as before.

**What it deliberately is not.** It is the one place the engine hands over Markdown without its
anchor map, by decision #36, which amends v1.1's Law 1 and checklist O8 for this surface alone: an
artifact never carries Markdown without its map. A passage the model wants to cite goes back
through `locate`, and text the projection added or joined lies in no node, so `locate` finds none
of it. No LangChain tool wraps `markdown`; that reopens on a named host.

**The README says how to install a release.** It said there was no published binary, which has
been false since 0.55.0; it now gives the download, the digest check and the Claude Code line.

### ParseBench, run as a diagnostic (2026-10-03)

ParseBench's 2,078 pages were run through `markdown --source` to find defects, not to publish a
comparison. Content faithfulness on its 506 text documents moved 0.2346 -> 0.6447; on
opendataloader-bench, NID moved 0.8810 -> 0.8849. Three rule ids move, so **an artifact from this
build is not comparable with a 0.63.0 one**.

- **A cross-reference row in use at offset 0 is read as null.** Byte 0 is `%PDF-`, so the row
  names no object (PDF 32000-1 §7.3.10), and qpdf reads it so. Quartz PDFContext writes such rows
  for objects it numbered and never wrote; the open-time check refused 256 of the 506 documents on
  them, and a `/Contents` entry naming one refused its page.
- **`MacRomanEncoding` is read above ASCII** (`cmap_data_version` `annex-d-encodings-3`), at the
  113 codes where pdf.js 5.7.284 and Ghostscript 10.06.0 give one glyph name. The fifteen they
  dispute stay refused. Its 0x27 and 0x60 are `quotesingle` and `grave`, where the reader gave
  `StandardEncoding`'s curly quotes. A run holding such a code was omitted and counted under
  `broken-font-encoding`; every `’`, `à` and `œ` of a Quartz-made document dropped its run.
- **Four joins that broke a word mid-line** (`markdown-blocks-v12`, `html-blocks-v12`):
  - two runs of one marked-content sequence join across a gap narrower than a word gap in their
    font — 22,116 pairs on 102 of the 506 documents opened a block mid-word;
  - the reach cap is twice the font's median glyph, where it was the median plus one glyph of
    slack — 1,468 abutting pairs on 134 documents;
  - a font that draws no space alone takes a quarter of its median glyph for a word gap, where
    it had none and joined only inside the 12-centipoint epsilon;
  - two abutting runs of one table cell, or of one list item, join with no space, where a cell
    read `M I S S I O N`.

  The last two constants are this engine's, measured on two corpora, where 0.47.0 refused a tuned
  gap epsilon; `MARKDOWN_RULE_BLOCKS_V12`'s doc says where each number comes from.
- **A line set skewed is one line** (`markdown-blocks-v12`, `html-blocks-v12`): a run whose
  baseline sits less than a tenth of its font's median glyph from the run before it continues the
  line, where an exact baseline was required — a scanner's text layer, or a page drawn a fraction
  of a degree off, moved a few centipoints from run to run and projected one block per run.
  ParseBench content faithfulness 0.6613 -> 0.6627; opendataloader-bench unchanged.
- **A space drawn in a font that draws only spaces carries the line** (`markdown-blocks-v12`,
  `html-blocks-v12`): Word sets a document's spaces in fonts of their own, and with no glyph of its
  own measured such a space ended the line, so every word projected as a block of its own — mid-line
  on 75 of ParseBench's 501 text documents. Such a font is now measured by its spaces, corroborated
  by two runs as any other, which reaches 62 of the 75. ParseBench semantic formatting 0.4296 -> 0.4310, 3 documents up and none
  down; content faithfulness unchanged at 0.6633, 6 pages up and 4 down by at most 0.0063, where
  a line now read whole is a sentence the ground truth splits; grounding, tables and charts
  unchanged on every page; opendataloader-bench byte-identical.
- **A content stream of nothing but comments draws nothing, and the page is read.** PDF
  32000-1 §7.2.4 reads a comment as whitespace, but `lopdf` takes one only where the next token
  follows its line break, so a comment-only stream joined to the next made it drop the rest of the
  page, and the page was refused. Canon scanners write `% CANON_PFINF_TYPE0_TEXTON` as a page's
  first stream; three ParseBench pages read now, and nothing else moved.
- **An `/Identity-H` or `/Identity-V` font with no `/ToUnicode` costs its runs, not the
  document.** The code is the CID and two bytes wide, so a string splits and the pen advances as
  the document says; each run shown with the font is omitted and counted under
  `broken-font-encoding`, as a simple font's undecodable run is. Four of the 506 documents were
  refused whole over such a font, and one of them reads 1,096 runs and drops 9. A document where
  nothing decodes is still refused, and so is one drawing with a predefined CJK CMap, whose code
  widths this profile cannot read.

### Right-to-left lines read right to left (`right-to-left-lines-v1`, decision #54)

A new profile field, `right_to_left_rule`, `right-to-left-lines-v1` (the office profiles name it
`not-run-for-this-format`), and `unicode-bidi` 0.3.18 in `backend.components`, so
`profile_sha256` moves (`sha256:fbc11839…` -> `sha256:a6c1cb67…`).

- **A line whose right-to-left letters outnumber its left-to-right ones is read right to left.** A
  producer whose layout engine resolved bidi draws Hebrew and Arabic glyphs where they sit, left to
  right, so a run's text is the word reversed. The rule takes a line's glyphs where the page draws
  them — each code's characters whole, so a lam-alef ligature keeps its two letters' order, and each
  space the reader inserted a glyph of its own — and the Unicode Bidirectional Algorithm gives the
  order they are read in, numbers and Latin inside left to right. A line is runs consecutive in
  reading order, in one region, within a point and a half of one baseline.
- **Beside the drawn text, never over it.** Each run of such a line takes its place in reading
  order where its first glyph is read and carries `text_run.reading`: `text`, the same characters
  in reading order, and `synthesized`, the characters the reader inserted where they are read.
  `text`, `char_codes` and `synthesized` keep the order the page drew, and the record is refused
  where a reading holds other characters or flags others. A build that denies unknown keys —
  0.63.0 and earlier — refuses this build's extract of a document with one.
- **Markdown, HTML, grounding and `locate` read the reading**: a quote typed in logical order is
  found, its offsets counting into the reading, and a quote copied out of a viewer still matches
  `text`. A line read right to left is one block where its runs lie in one stretch of the ink the
  page drew, and a cell's text, ruled or tagged, is its runs' readings. No projection rule id moves:
  a representation without a reading projects as before.
- **`right-to-left-not-reordered` counts only the runs left unread**: on a line mostly left to
  right, on one where a run's glyphs would not be read together — a number begun in one run and
  finished in a run beside one of its letters — or on one holding a run of several right-to-left
  glyphs whose pen states no direction. A mirrored glyph, a bracket, keeps the character its font
  maps it to.
- **Measured** on ParseBench: content faithfulness 0.6633 -> 0.6657 (Arabic 0.29 -> 0.89, Hebrew
  0.31 -> 0.86, Farsi 0.26 -> 0.32, none down), semantic formatting 0.4356 -> 0.4365 (Hebrew
  0.00 -> 0.42); tables, charts and visual grounding unchanged on every page; overall 44.61 ->
  44.67. opendataloader-bench and the tree-stripped gate documents unchanged byte for byte. Not
  used: reversing each line after the projection (Arabic 0.46, a ligature's letters reversed with
  the rest), and moving an Indic vowel sign drawn before its consonant after it (0.005 on one page,
  and a Bengali page already in logical order broken).

### Layout units: lines joined by their own spacing (decision #38)

A new profile field, `layout_unit_rule`, `line-units-v1` (the office profiles name it
`not-run-for-this-format`), so `profile_sha256` moves.

- **On a document that declares no author structure, every text run carries `layout_unit`**, the
  1-based ordinal of the unit its line joined on its page: consecutive lines in reading order whose
  boxes sit no more than half a line apart, overlap across at least half the narrower width, are of
  one kind — body text, or an inferred heading of one level — and the next of which opens with no
  list marker. A table's runs, an `/Artifact`'s and a whitespace line get none.
- **A unit is where, never what**: it says lines read as one piece of text, not that the author
  wrote a paragraph, and no role is read from it.
- **The ParseBench adapter groups `ground` elements by it**, boxed by their union; where a run
  carries none, an element stays its own item.
- **Markdown and HTML join a heading unit's lines** (`markdown-blocks-v12`, `html-blocks-v12`): a
  heading set on two lines is one heading line, its line break one space counted under the new
  structural erasure `layout-unit-line-joins-v1`. Body text keeps its lines: joining every unit
  was measured and cost ParseBench content faithfulness on 170 pages, since a list set without
  markers reads as one paragraph once joined.
  ParseBench semantic formatting 0.3502 -> 0.3623 (titles 0.3638 -> 0.3837, hierarchy 0.3174 ->
  0.3357), content faithfulness 0.6623 -> 0.6633, overall 33.11 -> 33.37; opendataloader-bench MHS
  0.5398 -> 0.5476, five documents up and one down, `01030000000181` 0.0856 -> 0.0576 — accepted
  with the two falls below (decision #39).
- **Measured** on ParseBench, with the benchmark's own scorer: visual grounding 0.2267 -> 0.4028,
  overall 28.70 -> 32.23; content, formatting and tables unchanged. Nothing moves on
  opendataloader-bench, whose Markdown the units do not touch.
- **`line-units-v2`: a unit is cut where a piece of text ends short.** Each line is read as its
  pieces — its runs, cut wherever the gap between two of them is wider than the line's height —
  and the pieces of one unit that follow each other in reading order are cut before a piece when
  the piece before it ends more than ten of the piece's heights left of their widest piece's right
  edge: the last line of a paragraph set with no space after it, a list item set without a marker,
  a label set apart from its value on one line. ParseBench visual grounding 0.4490 -> 0.4676, content
  and formatting unchanged (0.6627, 0.4061 -> 0.4063); opendataloader-bench unchanged. Measured
  first as a split of the adapter's items, where ten line heights scored above four, six, eight,
  twelve, sixteen and twenty-four and above a share of the unit's width; in the engine a gap of one
  line height between pieces scored above a half, seven tenths, one and a half and two.

### The benchmarks are published (decision #108)

The README gains a Benchmarks section. On ParseBench this engine scores **50.67** and places 2nd of
the 10 open-source local parsers on its leaderboard; on opendataloader-bench it scores **0.791** and
places 9th of 13, at 0.036 s a page. Its rows are measured here with each benchmark's own scorer at
a named commit; every other row is copied from the benchmark's published results. The owner
reversed the rule that kept these numbers private, and O26, North Star row 35, D3, the roadmap, the
capability page, the README's "will never" list and the measurement pages now say so. The README's
table paragraph, which still said the engine emits nothing for a table with no tags and no rules,
now names the eight rules. No engine change: no rule id and no `profile_sha256` moves.

### A number on a bar and one past its end, a series coloured by category, bars that overlap (decision #107)

Folded into `bar-labels-v3`, which no release carries yet, so no rule id and no
`profile_sha256` moves.

- **A bar that prints a number on it and one just past its end reads the one whose reading of the
  chart stands.** The chart is read with each such bar taking the number on it, and with each
  taking the one past its end; where one reading stands, or both read alike, it is taken, and where
  both stand and differ, or neither does, such a bar reads neither, as before; a bar left three
  numbers, or two both on it or both past its end, reads neither. A bar printing its
  value on it and a change over it reads its value; a bar printing a rank on it reads the value past
  its end; a line's numbers set on the bars it crosses agree with the bars' order as well as the
  bars' own do, and are read as neither.
- **One colour every group holds, beside a bar in a colour no other group holds, is two series**:
  the second coloured by category, named by the one name its colours' swatches carry, and by none
  where they carry several.
- **Bars side by side may overlap**, by a quarter of the narrower's width at most.
- **Why this piece**: told "E-Government Survey charts", the survey's figure 2.3 draws each
  region's 2022 bar in one grey and its 2024 bar in the region's own colour, three points over the
  grey one, its values on the bars and a change over the grey ones: the column reader split each
  pair, the series reader asked colours two groups hold, and a bar two numbers stood on took
  neither. The prototype took the number on a bar first, and read `SSIF-Visa-Report` p7's line
  percentages — set on its bars, and in the bars' order — as the bars' values; the trade check
  caught it, and the order now decides. The shipped build's check then caught a stack the column
  reader does not join (`01030000000038`, opendataloader-bench), each first segment taking the top
  segment's number past its end over its own and its neighbour's on it; a bar now chooses only
  between two numbers.
- **Measured** on ParseBench: charts 0.1683 -> 0.1726, 5 pages up and none down — the
  E-Government Survey's p63 0 -> 1.0 and p99 0 -> 1.0 (each 2024 bar prints the 2022 value on it
  in brackets, which reads as negative and goes against the order, and its own past its end),
  `Digital_News-Report_2022` p55 0.75 -> 1.0, `deloitte-2025-global-automotive-consumer-study`
  p8 0.6 -> 0.7 and 0.4 -> 0.5 (two copies); tables, content faithfulness, semantic formatting and
  visual grounding unchanged on every page; overall 50.57 -> 50.66. Four tables more are read that
  no data point scores, each right against its drawing (the survey's p79, p81 and p103, the
  Partner survey's p7). opendataloader-bench unchanged on every document; the fabrication check
  unchanged (0 of 1,307 cells); the gate documents' 542 tables unchanged.

### A line that prints its ends alone is read at its ends (decision #106)

Folded into `point-labels-v1`, which no release carries yet, so no rule id and no
`profile_sha256` moves.

- **A line that prints a number at its first and last points and nowhere else keeps those two**,
  a row for its first category and one for its last; its category row may name its two ends alone.
  The line rule kept a series' numbers only where six points in ten carry one, which a line
  labelled at its ends never does, and asked the row under it to name eight points in ten, which a
  chart naming only its first and last years never does. No value is read off the line, and a
  higher end still never carries the smaller number.
- **Why this piece**: told "Lines labelled at their ends", the chart data points the page prints
  but no table of ours holds on `Digital_News-Report_2022` were read point by point: its line
  charts print each line's value at its first and last year only. Lines crowded at one end, whose
  end labels stack where several lines meet, keep one end each (p24, p11) and are not read: a line
  read at one end would ask a guard across lines, which this change does not add.
- **Measured** on ParseBench: charts 0.1650 -> 0.1683, 4 pages up and none down —
  `Digital_News-Report_2022` p15 0 -> 0.67, p12 0 -> 0.5 (country small multiples named only at
  their end years), p23 0.5 -> 1.0, p63 0.25 -> 0.5; tables, content faithfulness, semantic
  formatting and visual grounding unchanged on every page; overall 50.51 -> 50.57.
  opendataloader-bench unchanged on every document; the fabrication check unchanged (0 of 1,307
  cells); the gate documents' 542 tables unchanged.

### A line stroked wide is a bar, and what the page clips away feeds no chart (decision #105)

Folded into `bar-labels-v3`, `point-labels-v1`, `slice-labels-v1` and `ruled-rects-v13`, which no
release carries yet, so no rule id and no `profile_sha256` moves.

- **A straight line run along an axis and stroked solid a point wide or more is a chart's bar**:
  the box its stroke covers, its width measured through the CTM, a round or square cap reaching
  half a width past each end, in its stroke colour. Bars drawn as pills — a line stroked 28 points
  wide with round caps — were no bars at all: the bar reader read only what a fill paints.
- **What the page clips away feeds no chart**: where every clip path set is one rectangle, a run
  whose origin lies more than a point outside it is no chart's label, and a path whose middle does
  is no bar, swatch, line, mark or slice. A clip of any other shape leaves what it clips read. Nor
  is such a fill the paint beneath an inset cell any longer, which the ruled rule reads.
- **A legend's swatch names bars of its colour give or take five thousandths** in each component.
- **Why this piece**: told "Chart printed values" and then "Bars drawn as wide strokes", the chart
  data points the page prints but no table of ours holds were read for the bar-labels rule's own
  reason: 0.41 of 2.19 overall points sat on no bars it found, and `Consultancy-in-Spain` draws
  every bar as a stroked line. Read as bars, they moved nothing: each page also draws a copy of its
  legend, in another language and the bars' exact colours, where its clip hides it, and the rule
  named the series from it; the legend a reader sees is painted two thousandths off the bars'
  colours. The owner chose "Build all three if trades hold".
- **Measured** on ParseBench: charts 0.1633 -> 0.1650, 3 pages up and none down —
  `Consultancy-in-Spain` p16 0 -> 0.5, and two pages of the E-Government Survey whose duplicate
  labels sit outside their clips, p101 0.25 -> 0.5 and p77 0 -> 0.2; tables 1 page up and none
  down, `Coca Cola 10-k` p107 0.08 -> 0.10, a ruled table's rows read now that a fill its clip
  hides is no paint beneath its cells; content faithfulness, semantic formatting and visual
  grounding unchanged on every page; overall 50.47 -> 50.51. opendataloader-bench unchanged on
  every document; the fabrication check unchanged (0 of 1,307 cells); the gate documents' 542
  tables unchanged.

### A number another bar reads alone is not this bar's (decision #104)

Folded into `bar-labels-v3`, which no release carries yet, so no rule id and no `profile_sha256`
moves.

- **A bar segment that could read two numbers or more sets aside each that just one other segment
  reads alone, and reads the one left**; where the chart is then refused, it is read with none set
  aside. Thin bars set side by side each print their number past their own end, and where the
  second is the longer its number lies just past the first's end as well: the first could read
  both, so it read neither, and a series carrying a number on too few of its bars was dropped. The
  E-Government Survey's figures of two horizontal bars per category, some 6 points thick, now read
  both series.
- **Why this piece**: told "Chart printed values", the chart data points whose value the page
  prints and no table of ours holds were read for the bar-labels rule's own reason, from a scratch
  build naming it: of 2.19 overall points, 0.41 sit on no bars this rule finds, and 0.31, 54 data
  points on 26 pages, on a bar that could read two numbers — the largest share one change could
  take. Built without its last clause, the rule refused one chart not drawn to scale
  (`2025-Business-Megatrends-Outlook` p25 0.8 -> 0: a number left to a bar went against its
  length), so where the reading with numbers set aside is refused, the reading without stands.
  The owner chose "Build P104".
- **Measured** on ParseBench: charts 0.1590 -> 0.1633, 9 pages up and none down —
  `(Web_version)_E-Government_Survey_2024` p172 to p175 0.8, 0.6, 0.4 and 0.6 -> 1.0,
  `Digital_News-Report_2022` p52 0.75 -> 1.0, `ADL_Future_of_automotive_mobility_2024` p10 0.7 ->
  0.9; the data points on a bar that could read two numbers 54 -> 42; tables, content
  faithfulness, semantic formatting and visual grounding unchanged on every page; overall 50.39 ->
  50.47. opendataloader-bench unchanged on every document; the fabrication check unchanged (0 of
  1,307 cells); the gate documents' 542 tables unchanged.

### A line set at its page's own leading continues its unit (decision #103)

Folded into `line-units-v5`, which no release carries yet, so no rule id and no `profile_sha256`
moves.

- **A line further below its unit than half its height still continues it where its page sets its
  lines that far apart**: where its gap is within the page's body leading — the median gap from
  one body line to the next it could continue, in twentieths of the lower line's height, read where
  the page sets three such gaps or more — and a twentieth more, where it opens with a word, a letter
  or a digit on a piece of more than one glyph, and where it starts no more than its own height
  right of where the unit starts. A page setting its lines a line and a half apart read each line
  as a unit of its own; it now reads its paragraphs, and a paragraph's own space, wider than its
  lines', still opens the next. A bullet the marker clause does not know (`✪`), a symbol font's
  bullet read as a letter (`Ȟ`) and an entry set in past its height keep their items apart.
- **Why this piece**: told "Split text units", the 697 `Text` elements ParseBench's visual grounding
  could not place, though the units of ours inside each would place it joined, were read for the
  clause that opened each unit: the gap clause alone parted 57 of them on 28 pages. Raised across
  every page, half a line joins as many lines of two ground-truth elements as of one — 0.5 to 0.7
  joins 357 lines of one element and 361 of two — so half a line stays; read against the page's
  own leading, 281 lines of one element join for 37 of two, and the word and the start the line
  must open with leave 253 for 8. The owner chose "Build P103, trades taken".
- **Measured** on ParseBench: visual grounding 0.5806 -> 0.5859, 8 pages up and 2 down —
  `9d21767c…` 0.15 -> 0.85, `8908b703…` 0.33 -> 0.83, `ac4c1fcc…` 0.25 -> 0.75; `dec97470…`
  0.91 -> 0.74, a list of four entries set without markers at its paragraph's leading now one unit,
  and `annual-report-2020` p48 0.24 -> 0.22, two numbers drawn inside an infographic now one unit;
  content faithfulness one page down by 0.0003 and one up by 0.0001; tables, charts and semantic
  formatting unchanged on every page; overall 50.28 -> 50.39. opendataloader-bench unchanged on
  every document, whose Markdown the units do not touch but for headings; the fabrication check and
  the gate documents' tables unchanged. The two falls were the owner's to take, and taken.

### A string set under character spacing of an em or more is a run per glyph (decision #102)

Folded into `advance-over-font-envelope-v2`, which no release carries yet, so no rule id and no
`profile_sha256` moves.

- **A string shown under `Tc` of an em or more is a run per glyph, each its own width**: each
  glyph's run starts where the glyph is drawn, and its advance and box end where its own width
  does, so the spacing after it is a gap between runs. Every other string is one run, as before. A
  producer setting a row of figures as one `TJ` under 3.59 ems of spacing, closed between strings
  by numbers as wide, read as one cell, `32483380`, where the page draws `3`, `24`, `83` and `380`
  (`KEY.2014` p103); it now reads four. A string holding a code of no known width stays one run,
  with no box, and spacing under an em — the tracking of ordinary type — keeps a string whole.
- **Why this piece**: told "Census: multi-table pages", the 75 tables the whitespace rule missed
  had no one cause, but one ran through several: 40 of ParseBench's 503 table pages set strings
  so, and none of the gate's documents. The owner chose "Build P6, trades taken".
- **Measured** on ParseBench: tables 0.5833 -> 0.5871, 10 pages up and none down — `KEY.2014` p103
  0.14 -> 0.79, `SERFF_CA_random_pages 1` p1551 0.00 -> 0.43; content faithfulness 0.6739 ->
  0.6746, 8 pages up and 1 down — `text_ocr__santacruz` 0.664 -> 0.662, a line of OCR dots one of
  which now passes the subscript test; visual grounding 0.5805 -> 0.5806; charts and semantic
  formatting unchanged on every page; overall 50.19 -> 50.28. opendataloader-bench: reading order
  0.0003 and 0.0005 lower on `01030000000030` and `01030000000031` and headings 0.0002 lower on
  `01030000000031`, a math font's two parentheses drawn far apart now read apart (`ð Þ`); every
  other document unchanged. The fabrication check and the gate documents' tables unchanged. `tag`
  now refuses `SERFF_CA_random_pages 1` p687, one of whose strings the cut places in two blocks —
  the refusal the writer already gives a `TJ` whose strings it places in two. The three trades
  were the owner's to take, and taken.

### Tables stacked on one set of columns are tables of their own (decision #101)

Folded into `ruled-rects-v13`, which no release carries yet, so no rule id and no `profile_sha256`
moves.

- **Three grids or more sharing their column lines are one table's bands only where a row of the
  table sits between them**: text no grid holds, set between a grid and the nearest of the others in
  two of their columns or more. A rate filing's tables set one under another on the same columns,
  each boxed with its own title and whitespace between, now stand; a table shaded in bands, its
  unshaded rows between the bands, still has its bands left out as fragments of it.
- **Why this piece**: told "Untraced ruled grids", the census found such grids already read group
  by group and then left out as bands (`AZ LIC Rate Tables` p60, `SERFF_CA_random_pages 1` p22); the
  owner chose "Build P5, trade taken".
- **Measured** on ParseBench: tables 0.5821 -> 0.5833, 2 pages up and 1 down — `FBLB-134215544`
  p46 0.61 -> 0.52, seven near-identical tables paired differently, a trade the owner took; charts,
  content faithfulness, semantic formatting and visual grounding unchanged on every page; overall
  50.16 -> 50.19. opendataloader-bench unchanged on every document; the fabrication check unchanged;
  the gate documents' tables unchanged but for two ruled grids read where their tagged originals
  declare tables.

### A band of abutting fills of one colour is one cell (decision #100)

Folded into `ruled-rects-v13`, which no release carries yet, so no rule id and no `profile_sha256`
moves.

- **Two cells side by side that a ruled grid read on one band are one**: in one row and over the
  same rows, each holding text over columns the row under it divides, each box a rectangle a fill
  alone painted, the two of one colour and abutting, and nothing else drawn along the edge they
  share — `Weekdays` and `to The Bronx`, set on two fills of one grey over a timetable's stations,
  are one title. A striped body row's label and value, over a row that divides neither, stay two;
  so does a cell on one column. The table's cross-check is taken again over the cells it then has.
- **Why this piece**: found while measuring decision #99 — the timetable pages' title band, drawn
  as two abutting fills with no rule between them, read as two cells; the owner chose "Title band
  of abutting fills".
- **Measured** on ParseBench: tables 0.5783 -> 0.5821, 4 pages up and none down — `1 timetable
  (1)` p2, p7 and p27 to 1.00, p6 0.49 -> 0.87; charts, content faithfulness, semantic formatting
  and visual grounding unchanged on every page; overall 50.09 -> 50.16. opendataloader-bench's 200
  Markdown files byte-identical; the fabrication check and the gate documents' 541 tables
  unchanged.

### A column group's head and the row that divides it are the HTML header (decision #99)

Folded into `html-blocks-v12`, which no release carries yet, so no rule id and no `profile_sha256`
moves.

- **HTML writes a header where a table's own spans say one is there**: a first row holding cells
  that span columns, each divided by the row under it into two cells or more that span no rows and
  reach past it nowhere — `Total Book of Business` over nine column names, `Basic Limit` over four
  limits — is written with that row as `<th>` in a `<thead>`, the rows below in a `<tbody>`. Every
  other cell is still a `<td>`: the projection reads no `/TH` and infers no header from what a cell
  says. Markdown is unchanged.
- **The ParseBench adapter** takes a table from the HTML projection wherever a cell spans, `<th>` or
  `<td>` alike.
- **Why this piece**: told "Census: table title rows, spans", 88 tables on 65 ParseBench pages carry
  a merged cell and reach the scorer through our HTML, every cell `<td>`; the scorer can then promote
  only one row to a header, and a header of two rows matched no column.
- **Measured** on ParseBench: tables 0.5740 -> 0.5783, 7 pages up and 1 down — `FBLB-134215544`
  p112 0.34 -> 0.32, its table headed as its ground truth heads tables but the page's several tables
  paired differently, a trade the owner took; charts, content faithfulness, semantic formatting and
  visual grounding unchanged on every page; overall 50.00 -> 50.09. opendataloader-bench's 200
  Markdown files byte-identical; the fabrication check and the gate documents' 541 tables unchanged.

### A section number set beside its title takes it (decision #98)

Folded into `markdown-blocks-v12` and `html-blocks-v12`, which no release carries yet, so no rule id
and no `profile_sha256` moves.

- **A number set beside its title in a size or a weight of its own joins it**: a bold `5` before a
  heading `Fund Type`, a display `2.1` before a smaller heading, a heading `7` before a plain
  `PENYULUHAN`. Decision #65 joined a number and its title only as headings of one level on one
  line, so these stood as two blocks. Now they join where the number stands out — a heading or
  bold — the title does too or the number is a heading, and the title opens just after the number:
  past its middle, within three of its heights of its right edge (`NUMBER_TITLE_GAP_HEIGHTS`), its
  baseline inside the number's box. A folio set in a page's corner stands beside no title.
- **Why this piece**: told "Census: number beside title", 34 ParseBench titles failed on 12
  documents with their number in a block of its own.
- **Measured** on ParseBench: semantic formatting 0.5100 -> 0.5127, 4 pages up and none down;
  content faithfulness 0.6738 -> 0.6739, 3 up and none down; tables, charts and visual grounding
  unchanged on every page; overall 49.95 -> 50.00. opendataloader-bench's 200 Markdown files
  byte-identical; the fabrication check and the gate documents' 541 tables unchanged.

### Figures and images name the runs drawn inside them (decision #97)

Folded into representation schema `0.8.0`, which no release carries yet; no rule id and no
`profile_sha256` moves.

- **`FigureRecord::runs_inside`**: the ids of the text runs whose origin the region's box holds, in
  reading order — a chart's labels and values — by the test the figure rule already counts a box's
  text by.
- **`ImageAttributes::runs_inside`**: the same for the runs set over an image's placement; a
  placement with no axis-aligned rectangle names none.
- **An index, not a claim**: every run stays a node, in reading order and in every projection's
  text; Markdown and HTML write the same text, and only their `representation_sha256` moves,
  wherever a page holds a figure or an image. The draft schema lists both fields.
- **Why this piece**: told "Pictures carry their text", ParseBench passes a picture only where its
  text matches the ground truth's, and an item with no text is none to it — 216 pictures placed
  right failed so. The adapter now gives each `Picture` the text of the units with a run it names.
- **Measured** on ParseBench: visual grounding 0.5782 -> 0.5805, 31 pages up and none down; tables,
  charts, content faithfulness and semantic formatting unchanged on every page; overall 49.90 ->
  49.95. opendataloader-bench's 200 Markdown files byte-identical; the fabrication check and the
  gate documents' 541 tables unchanged.

### Headers set row by row, and years naming columns (decision #96)

Folded into `whitespace-tracks-v15`, which no release carries yet, so no rule id and no
`profile_sha256` moves.

- **A header set row by row is one header row**: a column name wrapped onto two lines or more —
  `Year Ending` over `December 31,` — whose every line names every column opened the table at its
  first line, each line a row, and the lower read as a row of data. The first two to four rows, or
  the header a band made and the rows under it, that each hold a cell on every column repeating no
  value its column holds, read as a header's line and sit closer to each other than the first row
  below sits to them, are now one header row, each column's lines top to bottom.
- **A header's line may name years**: two cells or more each a year and nothing else, over columns
  of numbers that hold none — `2024 | 2023` under `Fiscal` — are the header's. A single year beside
  words is still a value.
- **Why this piece**: told "Table headers on several lines", 59 ParseBench table pages read their
  grid right but matched almost no records; the ground truth writes a wrapped column name as one
  header cell, and no column of ours matched it.
- **Measured** on ParseBench: tables 0.5682 -> 0.5740, 8 pages up and none down; content
  faithfulness, semantic formatting, charts and visual grounding unchanged on every page; overall
  49.78 -> 49.90. opendataloader-bench's 200 Markdown files byte-identical; the fabrication check
  and the gate documents' 541 tables unchanged.

### Icons, and the panels of a column of text (decision #95)

Folded into `figure-regions-v1`, which no release carries yet, so no rule id and no
`profile_sha256` moves.

- **An icon is a figure**: a cluster of one or two painted paths, one of them drawing more than
  rectangles and axis-aligned lines — a curve, a slant, a polygon — with no text set inside it and
  its longer side at most four times its shorter. Until now a cluster needed three paths, and an
  icon drawn in one or two read as nothing. A lone rectangle is still a panel or a rule, and a
  rule set in a margin as one path is still none.
- **A panel holding a column of text joins no drawing**: a path whose box holds 120 characters of
  text or more, however short its lines. The 60-character prose test missed a narrow column's
  shaded background, which set every icon on it into one region with it.
- `Interpreter::painted` records, beside each path's box, whether the path is shaped.
- **Why this piece**: told "Census: vector figures", of the 922 pictures visual grounding failed,
  484 sat inside one of our regions far larger than they and 183 were icons drawn in one path or
  two, near no other path.
- **Measured** on ParseBench: visual grounding 0.5677 -> 0.5782, 61 pages up and 3 down — each a
  figure drawn on a background holding 120 characters of its own labels, which the panel clause
  now leaves out, so the figure reads in part — a trade the owner took; 211 more pictures placed,
  every other class of element as before; tables, charts, content faithfulness and semantic
  formatting unchanged on every page; overall 49.57 -> 49.78. opendataloader-bench's 200 Markdown
  files byte-identical; the fabrication check and the gate documents' 541 tables unchanged; their
  tree-stripped copies 265 -> 277 regions.

### A tagged document whose tree tags no heading has its headings read (decision #94)

Folded into `type-size-v7`, `markdown-blocks-v12` and `html-blocks-v12`, which no release carries
yet, so no rule id and no `profile_sha256` moves.

- **The heading rule runs where a document's structure tree tags no heading**: no element the tree
  binds content under is an `H` or `H1`–`H6`, read through its `/RoleMap`. Until now it ran only
  where the document declared no author structure, so a Word-style producer's tree, tagging every
  line a `/P`, left the document with no heading at all. A tree tagging one heading or more keeps
  the gate closed. `headings-inferred-from-type` names the tree as its precondition, and every
  heading in the artifact is still this engine's measurement and none the author's
  (`docs/28-HEADINGS-SCOPE.md` §6.1, amended).
- **A heading set on two lines there is one heading**: a tagged page has no layout unit to join
  them, so its next line of its level under one parent element, set straight below it within its
  height and over it, continues it — unless the first line ends a sentence, names what follows
  with a colon or ends in a hyphen, the second opens with a number or a marker, or a line in
  capitals stands over one that is not. **Labels there join under one parent element only.**
- **Why this piece**: told "Census: titles read as text", of the 652 titles ParseBench's formatting
  pages fail with Markdown, 283 sit on text we never read; of the 370 our Markdown holds, the
  heading rule's own trace put 140 on 44 tagged pages whose trees tag no heading, where it never
  ran — the largest cause with one fix. Bold labels a little smaller than the text (133
  sections in visual grounding) and enumerated labels (`a.`, `iv.`) were measured and not taken:
  the first traded pages both ways, the second moved two.
- **Measured** on ParseBench: semantic formatting 0.4952 -> 0.5100, 23 pages up and 4 down —
  `text_simple__Earth-Day-Document-003` 0.5 -> 0, a heading writing its `nd` without its
  superscript; `wclb` 1.0 -> 0.75, a four-line title block read as one heading; `hausa` 0.83 ->
  0.73, its headings' levels against its ground truth's order; `text_multicolumns__zh` 0.30 ->
  0.23, a Chinese label joined to the English line under it — a trade the owner took; content
  faithfulness 0.6737 -> 0.6738, four pages up and nine down by 0.017 at most; visual grounding
  0.5679 -> 0.5677, one page up and one down; tables and charts unchanged on every page; overall
  49.28 -> 49.57. opendataloader-bench unchanged on every document; the heading bounds' eleven
  documents, every one tagging its headings, read as before; the fabrication check and the gate
  documents' 541 tables unchanged.

### A bare CFF or Type 1 program names its weight (decision #93)

Folded into `page-observations-v4` and `type-size-v7`, which no release carries yet, so no rule id
and no `profile_sha256` moves.

- **A font's program names its weight where its name cannot be read**: a bare CFF program's Top
  DICT `Weight` and a Type 1 program's `FontInfo` `/Weight` — programs `skrifa` does not open — are
  read for a font whose name's style says neither weight nor slant: `HelveticaNeueLTStd-Bd`, `-Hv`,
  `-Blk`, `Futura-Bol`, TeX's `CMBX12`, `BreeSerifSb`. The class a font's words state — a weight
  word in its name's style, else its program's — makes it bold from 600 up (`-Demi` too, now a
  weight word), and is its weight class after its descriptor's and its `OS/2`'s, so `JPMAMProMed`
  over `JPMAMProLig` text reads a class heavier, as decision #82 reads it.
- **Medium only where the name says Medium too** (`-Md`, `Med`): PostScript's own faces name their
  book weight Medium — Helvetica, Courier, Computer Modern's `CMR10` — and read as 500, a paper's
  `n = 32` set in `CMMI10` over Times read bold.
- **A name whose style says a weight or a slant is read by that alone**: where name and program
  disagree, the program is as often the one wrong — every `Degular` face's names itself
  Extra-bold, `MaerskTextProp-Bold`'s Regular — and read first it set a whole page bold.
- **Why this piece**: of the 764 bold rules failing on ParseBench pages with Markdown, 289 sit on
  text the run list does not hold, 226 under runs no signal marks bold, 212 under runs already bold
  where the page's structure splits the phrase; 4,259 characters on 12 pages are set in faces
  whose own program says Bold, Heavy or Demi, and 43 failing bold and title rules lie under them —
  told "Census: formatting", the one cause with a single fix.
- **Measured** on ParseBench: semantic formatting 0.4848 -> 0.4952, 9 pages up and none down
  (`text_multicolumns__esd_end` 0 -> 0.97, `fund2col` 0 -> 0.87, `sbi` 0.42 -> 0.97,
  `text_sparse__answer` 0.18 -> 0.88, `pap_2col` 0.41 -> 0.88); visual grounding 0.5670 -> 0.5679,
  six pages up and one down — `sig-alternate-sample` p3 0.69 -> 0.56, whose `CMBX9` captions now
  read as bold labels where its ground truth reads text, a trade the owner took; content
  faithfulness one page up and one down by 0.0002 at most; tables and charts unchanged on every
  page; overall 49.05 -> 49.28. opendataloader-bench unchanged on every document; the heading
  bounds' eleven documents read as before, line for line; the fabrication check and the gate
  documents' 541 tables unchanged.

### Names beside a bar, units, wrapped categories (decision #92)

Folded into `bar-labels-v3`, `point-labels-v1` and `slice-labels-v1`, which no release carries
yet, so no rule id and no `profile_sha256` moves.

- **A series is named beside its bar**: one no legend names takes the lines set beside its bar —
  left of a vertical chart's first column, or else right of its last — level with it, within a
  column's width, no number but a year, none as long as a line of prose, each a line under the one
  before, and none another series' name holds.
- **Numbers compare by their unit's size**: `4.0bn` is larger than `600m`, `999k` smaller than
  `1m`. The order a chart's numbers must keep with its bars, a line's with its points and a pie's
  with its slices compared their digits alone.
- **Categories whose first lines repeat read the lines they wrap onto**: `Europe` / `Flood` and
  `Europe` / `Earthquake` were refused as two `Europe`s.
- **Why this piece**: offered after #91 with a census of the stacked charts still failing — 40
  rules on six pages — the owner chose "Names, units, wraps": `67c07d7f417ce` p43 needed all three,
  and the names also name three more pages' series. Not taken: a stack labelled in shares of its
  own height, bars drawn against their numbers, one stack alone, categories in two tiers.
- **Measured** on ParseBench: charts 0.1554 -> 0.1590, 4 pages up and none down (`67c07d7f417ce`
  p43 0 -> 0.9, `Activate_Consulting_Technology_&_Media_Outlook_2026_(10)` p60 0 -> 0.8 and p25
  0.5 -> 0.6, `Visa-Fiscal-2025-Annual-Report` p10 0.2 -> 0.4); tables, content faithfulness,
  semantic formatting and visual grounding unchanged on every page; overall 48.98 -> 49.05. Line
  and pie tables unchanged; opendataloader-bench unchanged on every document; the fabrication
  check and the gate documents' 541 tables unchanged.

### Small multiples read as one table (decision #91)

Folded into `bar-labels-v3`, which no release carries yet, so no rule id and no `profile_sha256`
moves.

- **Panels side by side are one chart**: horizontal charts set side by side — each the nearest
  right of the last and level with it — that read no categories of their own, while eight in ten
  of their groups stand at the heights of the first's categories, are panels of one chart, read
  left to right while each reads. Each is named by the lines just over its bars, over no other
  panel, no number but a year; a panel without a title is none.
- **One table**: a row per category, a column per panel and series, each panel's title over its
  columns in a cell spanning them, and the series' names under the first panel's alone — a printed
  label sits in one cell, so a legend set once names one panel. Panels of one series each are named
  by their titles, one header row and no span. A title set between a legend and its panel no
  longer hides the legend.
- **Why this piece**: offered after #90 with a census of the 725 chart rules still failing, the
  owner chose "Census: small multiples": one survey fails 28 rules on panels sharing one category
  column and one legend. Shown that only the first panel and panels of one series can be named
  whole — about +0.12 of the +0.36 — the owner chose "Small multiples".
- **Measured** on ParseBench: charts 0.1485 -> 0.1554, 7 pages up and none down
  (`US_Professional_Services_Partner_Compensation_Survey_2024` p26 0 -> 1.0, p24 0 -> 0.8, p25
  0 -> 0.6, p27 0.25 -> 0.75, p22 and p9 0 -> 0.4; `(Web_version)_E-Government_Survey_2024` p79
  0.25 -> 0.5); tables, content faithfulness, semantic formatting and visual grounding unchanged on
  every page; overall 48.84 -> 48.98. opendataloader-bench unchanged on every document; the
  fabrication check and the gate documents' 541 tables unchanged.

### A pie's printed values read as its table (decision #90)

A new rule, `slice-labels-v1`, under a new profile field, `table_detection.pies`; the office
profiles name it `not-run-for-this-format`. `profile_sha256` moves `6028b8a5…` -> `698a7924…`.

- **A slice** is a filled path of curves with one point every other point it reaches lies one
  distance from: its centre, where its straight sides meet, the path drawn from it or ending at it.
  Slices about one centre, of one radius, turning a full circle between them, two or more, are a
  pie; a slice drawn again, or within a larger one of its colour, counts once. A circle has no
  centre point and is no slice: a donut's hole, a legend's dot.
- **Each number goes to the pie whose rim it stands nearest**, within the pie's radius, and one set
  over a pie's centre is no slice's. A pie takes as many as it has slices, nearest its rim first,
  all of one kind — percentages or not — and matches them to its slices in their order round the
  centre: numbers set beside a pie on leader lines keep its slices' order, though a small slice's
  number stands over the next slice. Each stands within a quarter turn of its slice, no second
  turn sets them as near, and a slice a tenth larger than another never carries a smaller number —
  a number in brackets by its size.
- **A slice is named** by the label beside a legend swatch of its colour, or by the lines just over
  its number where the legend cannot tell two slices of one colour apart. **A pie is named** by the
  label in its hole, or the line just over it, where that line is no number but a year and ends in
  no full stop. Pies side by side, sharing a colour, are one table: a row per slice, a column per
  pie.
- **Folded in** (`bar-labels-v3`, `point-labels-v1`, which no release carries): a number may end in
  `b`, for billions, as `$1,581B` — two bar charts more read, each right against its drawing, no
  page's score moved; and a legend set in rows names each row's swatch by its own line — a legend of
  two rows had read each name as both rows together.
- **Why this piece**: offered after #89 with a census of the 775 chart rules still failing, sorted
  by the kind of chart, the owner chose "Pies and donuts": five pages that read nothing, every pie
  on them drawn as vector slices, at most +0.17 overall.
- **Measured** on ParseBench: charts 0.1363 -> 0.1485, 9 pages up and none down
  (`FPA-guide-to-data-visualization` p20, `MonthlyTreasuryStatement_202411` p8 and `_202509` p8,
  `Technopak_Industry_Report` p18 and p6 and `WEF_The_Global_Public_Impact_of_GovTech_2025` p29
  0 -> 1.0, `us-global-outsourcing-survey-2024-report` p13 0.6 -> 1.0, `MonthlyTreasuryStatement_202509`
  p7 0 -> 0.3, `Renewables2025_1` p48 0 -> 0.22); tables, content faithfulness, semantic formatting
  and visual grounding unchanged on every page; overall 48.60 -> 48.84. opendataloader-bench
  unchanged on every document; the fabrication check and the gate documents' 541 tables unchanged.

### The line reader seats every number it can, and reads each chart's own axis (decision #89)

Folded into `point-labels-v1`, which no release carries yet, so no rule id and no
`profile_sha256` moves.

- **Every number a chart prints is some point's**: numbers are seated so that as many are as can
  be, each at the nearest point it can take. A chart setting each line's numbers under its points,
  the upper line's nearer the lower line's points than its own, had the lower line take them and
  leave its own out. Each point once kept its nearest number.
- **A series' numbers are of one kind**: where most of the numbers reaching a series' points end in
  a percent sign, one that does not is none of its values, and the other way round — a bar's `398`,
  set under a line of percentages' last point, stood nearer it than the line's own `4.6%`.
- **A line stroked segment by segment is one line**: strokes of one colour, each turned to run left
  to right, are joined where each next starts where the last ended and runs on to its right. A
  producer stroking each segment on its own, from its right end, drew no line this rule read.
- **A series' categories are the first row below its own lowest point**: `-v1` looked below the
  lowest point of every series set at the same places, and three charts stacked down a column read
  the bottom one's axis — a table whose box covered all three.
- **A label set across several points names none of them**: an axis's labels set so close they run
  together — `2024E 2028P 2029P` — reached over the points beside their own and named one; such a
  point is no longer counted against the row's eight in ten.
- **Why this piece**: told "Fix line misreads" after a census of the chart pages whose value sits
  in none of the page's tables, the line rule's tables were checked against ParseBench's rules, and
  each clause above was found by a misread — in a shipped table, or in what joining a line stroked
  in segments read next. Still open: `article_thebeatjun2025` p34 names its line from the label
  right of the legend's mark, `Average`, where its own, `Current`, is set on the mark's left.
- **Measured** on ParseBench: charts 0.1337 -> 0.1363, 3 pages up and none down
  (`2024_Annual_Financial_Review_Upstream_FINAL` p9 0 -> 0.7, `pdf_d2e0103f64cd` p29 0 -> 0.5,
  `article_thebeatjun2025` p22 0.1 -> 0.4); tables, content faithfulness and semantic formatting
  unchanged on every page; overall 48.55 -> 48.60. opendataloader-bench unchanged on every
  document; the fabrication check and the gate documents' 541 tables unchanged.
- **The trade, taken by the owner**: visual grounding 0.5671 -> 0.5670, one page down — layout page
  `fd97ccbb…` 0.91 -> 0.86, whose R&D chart, a line drawn in segments over bars, now reads as its
  table, right against the drawing, where the layout key draws a picture: the trade decisions #42
  and #66 took.

### A bar with rounded ends is a bar, and a legend's dot is its swatch (decision #88)

Folded into `bar-labels-v3`, which no release carries yet, so no rule id and no `profile_sha256`
moves.

- **A bar drawn with its ends or corners rounded is a bar**: a filled subpath of curves and
  straight sides only — two sides or more straight, none on a slant, every point it reaches on the
  edge of its box — is read as that box, by the chart rule alone; every other rule reads exactly
  the rectangles it read before. A circle draws no straight side, and a shape of straight sides
  alone no curve.
- **A legend's dot is a swatch**: the small marks a page fills — a dot, a diamond, a small square,
  which the line rule already reads — name a bar chart's series as a square swatch does, and a
  name that runs over the next entry's dot is no name, as it is over a square.
- **A rounded bar is never a swatch**: a bullet drawn as a small rounded bar of a series' colour,
  beside a line of a paragraph, stood as near as the legend and left the series unnamed —
  `Digital_News-Report_2022` p17 fell 0.75 -> 0.5 without this clause, as it did when decision #57
  measured rounded bars alone.
- **Why this piece**: told "Census: no bars found", the 24 chart pages whose printed values read no
  table because no bars were found (134 rules, at most +0.70 overall) were sorted by chart kind:
  lines 4 pages, rounded bars 4, pies and donuts 3, bars found but formed into no chart 4, bars
  drawn as other paths 2, and seven others each its own. Rounded bars had been measured twice and
  not used, with `-v2` and `-v3` (decisions #57 and #66): no page rose, for their legends draw dots.
- **Measured** on ParseBench: charts 0.1297 -> 0.1337, 4 pages up and none down
  (`salesforce-state-of-data-and-analytics-2nd-edition` p21 0 -> 1.0,
  `WEF_Navigating_Global_Financial_System_Fragmentation_2025` p12 0 -> 0.75,
  `Digital_News-Report_2022` p55 0.5 -> 0.75 and p63 0 -> 0.25); tables, content faithfulness,
  semantic formatting and visual grounding unchanged on every page; overall 48.47 -> 48.55. One
  chart table more on a layout page, `Micron-2025-Sustainability-Report` p80's stacked rounded bars,
  right against the drawing. opendataloader-bench unchanged on every document; the fabrication
  check and the gate documents' 541 tables unchanged.
- **Still not read**: `Consultancy-in-Spain` p10 and p16 draw their rounded bars through soft masks
  and shadings, and their numbers as outlines.

### A range is a category, and a title may sit over any part of its chart (decision #87)

Folded into `bar-labels-v3` and `point-labels-v1`, which no release carries yet, so no rule id and
no `profile_sha256` moves.

- **A range of two values is a category**: `$1.00bn–$5.00bn`, a survey's bracket of firm size,
  opens with a value, and the clause that refuses a value fused to a name (`0.6644 CP`, where small
  multiples are set close) refused it, so a chart of brackets read only those opening with a word.
  A label that is two values joined by a dash, whatever follows the second, is now a category; a
  value, a dash and a name still is not.
- **A chart's title may be set over any part of it**: the line just above a chart of one colour
  named its series only where it crossed the chart's centre, so a title set flush left and shorter
  than half the chart named nothing. The same title names a lone line chart's series. A line
  beside the chart is still no title, and hides none set over it. Measured with `bar-labels-v2`
  (decision #57) and not used then, as it moved no page; it moves two now.
- **Why this piece**: told "Census the next category sub-cause", the bar rule's category refusals
  were re-counted after #86 against the failing rules each one costs: a number under a bar 127
  groups on 14 pages but 1 rule, set on a bar 3 rules, a line of prose 2, a value fused to a name 18
  rules on 10 pages — a survey's brackets and small multiples' joined labels — and no label at all 5
  pages, each its own cause. Of the 62 rules whose series name went unread, a title off the chart's
  centre was the one clause shared across pages.
- **Measured** on ParseBench: charts 0.1276 -> 0.1297, 5 pages up and 1 down
  (`US_Professional_Services_Partner_Compensation_Survey_2024` p16 0.6 -> 1.0, p20 0.2 -> 0.6 and
  p14 0.4 -> 0.6, `(Web_version)_E-Government_Survey_2024` p79 0 -> 0.25,
  `CleanEnergyMarketMonitorMarch2024` p17 0.57 -> 0.71); visual grounding 0.5670 -> 0.5671, 1 page
  up and none down (`article_thebeatjun2025` p33 0.50 -> 0.57); tables, content faithfulness and
  semantic formatting unchanged on every page; overall 48.43 -> 48.47. opendataloader-bench
  unchanged on every document; the fabrication check and the gate documents' 541 tables unchanged.
- **The trade, taken by the owner**: `US_Professional_Services_Partner_Compensation_Survey_2024`
  p25 0.2 -> 0.0. Its two new rows are right against the drawing, but at the rule's tolerance of
  two characters the scorer finds its `2024` in the new `$2.01m–$3.00m` cell, and so no longer
  takes the bold legend line `2024 2022` above the table as that label.

### A chart's panel is no bar (decision #86)

Folded into `bar-labels-v3`, which no release carries yet, so no rule id and no `profile_sha256`
moves.

- **A rectangle drawn round all of a chart's bars is the panel the chart is set on, not a bar**,
  so a category label set on it is read: a chart drawn on a filled panel — a grey box under a
  quarter of the page, which the rule takes as a bar like any other filled rectangle — had every
  category label refused as set on a bar, and read no table. A strip that holds no bars is still a
  bar to the rule, and a label set on one is still no category.
- **Why this piece**: told "Census: charts", the chart pages were re-counted by why a printed value
  fails: 39 pages read no table though their values and labels are printed, at most +1.17 overall,
  and their charts split into many small causes — pies, lines, slanted year labels with no box,
  names set below icons, a sparse year axis. Told "Category labels", the bar rule's refusals were
  traced on every chart page: 78 categories on 19 pages refused as set on a bar, a panel among them.
- **Measured** on ParseBench: charts 0.1255 -> 0.1276, 3 pages up and none down
  (`2022_SPI_Benchmark_Executive_Summary` p20 0.4 -> 1.0 and p19 0.6 -> 1.0,
  `Visa-Fiscal-2025-Annual-Report` p10 0.0 -> 0.2); tables, content faithfulness, semantic
  formatting and visual grounding unchanged on every page; overall 48.38 -> 48.43.
  opendataloader-bench unchanged on every document; the fabrication check and the gate documents'
  541 tables unchanged.

### A tagged title's lines read on (decision #85)

Folded into `markdown-blocks-v12` and `html-blocks-v12`, which no release carries yet, so no rule
id and no `profile_sha256` moves.

- **On a tagged page, a bold line continues the bold line above it** where both are children of
  one kind of element and it opens with a lowercase letter, or decision #81's test says its column
  wrapped it: `**Building resilience across markets and society**`, a title a producer tagged one
  line per element. A tagged page carries no layout units, so the bold lines in a row stand for
  the unit, and the text they head is the body lines straight below that start where they start —
  a tagged page has no inferred heading to stop at. #81's other clauses hold: a line opening with
  a number or a marker, after one ending a sentence, set in capitals over one that is not, or
  after a hyphen keeps its line, and a broken word still closes up. Counted under
  `layout-unit-line-joins-v1`, as #81's join is.
- **Why this piece**: of the 120 bold and title rules still failing only on a phrase that wraps,
  30 fall on a tagged page that tags each line of a title as an element of its own, the largest
  of three causes; the wrap test alone, measured to the page's foot, read the full-width line far
  below as the column and kept every title apart.
- **Measured** on ParseBench: semantic formatting 0.4819 -> 0.4848, 10 pages up and none down
  (`text_multicolumns__3colceo` 0.57 -> 0.84, `text_multicolumns__2x` 0.70 -> 0.90); content
  faithfulness unchanged at 0.6737, 10 pages down by at most 0.006 where the ground truth keeps a
  title's lines apart, a trade the owner took; tables, charts and visual grounding unchanged on
  every page; overall 48.33 -> 48.38. opendataloader-bench NID 0.8874 -> 0.8875, 6 documents up
  and none down, TEDS and MHS unchanged; the fabrication check and the gate documents' 541 tables
  unchanged.
- **Measured and not used**: the wrap test alone, measured by the body lines straight below —
  formatting 0.4835, a title its author broke by hand (`across markets` / `and society`) still
  apart.

### One paragraph's runs are one block across its marked-content sequences (decision #84)

`struct_tree_rule` moves to `struct-tree-v3`, so `profile_sha256` moves. The projections' part is
folded into `markdown-blocks-v12` and `html-blocks-v12`, which no release carries yet.

- **A tagged binding names the element that holds its block of text**: `pdf_tagged.block_element`,
  the innermost citing `/P`, `/H`, `/H1`–`/H6`, `/Title`, `/Caption`, `/TOCI`, `/LI`, `/Lbl`,
  `/LBody`, `/TD` or `/TH`, after the document's `/RoleMap`, as the file numbers its object
  (`{"object": 33, "generation": 0}`). Absent where no such element cites the content, and where
  the one that does is a direct object the file does not number; never minted. `PdfObjectNumber`
  is new in the public API.
- **The runs one element holds are one block** in Markdown, in HTML, and in the blocks `locate` and
  the grounding projection read, across the marked-content sequences they cite. Word's export opens
  a sequence at every change of style and at every line, so a paragraph with a bold phrase in it
  projected a block per change and the bold phrase was cut from its sentence. Along a line a run
  joins where the page drew a space or no gap, and never drawn back over the run before it — a
  heading drawn twice to thicken it stays two lines; onto the element's next line with one space,
  where the baseline moved at least a glyph and the line does not end in a hyphen. Counted as the
  new structural erasure `block-element-run-joins-v1`.
- **Children of one kind of element join along one line** where no element holds them both — a
  producer that tags one line as several elements — as an untagged line's runs join, the next ink
  along the line, and never a heading with its text. Until now two marked-content ids never joined,
  whatever the geometry said.
- **Why this piece**: told "Census: bold splits", the bold and title rules ParseBench fails because
  a bold phrase sits in two blocks were traced to the runs on either side of each split: 70 of the
  133 tagged text documents change marked-content sequence mid-line, 1,329 times, every time a block
  break.
- **Measured** on ParseBench: semantic formatting 0.4771 -> 0.4819, 15 pages up and one down
  (`text_multicolumns__2col_simple` 0.00 -> 0.59, `text_simple__deploying` 0.49 -> 0.91); content
  faithfulness 0.6716 -> 0.6737, 22 pages up and 31 down by at most 0.018
  (`text_multilang__chinese2` 0.50 -> 0.85, `text_multilang__japan2` 0.48 -> 0.83); visual
  grounding 0.5644 -> 0.5670, two pages up and none down; tables and charts unchanged on every
  page; overall 48.14 -> 48.33. **The trade, taken by the owner**: where the ground truth keeps a
  paragraph's lines apart, or a bold line inside its paragraph as a line of its own
  (`text_multicolumns__ads`'s URL), the joined paragraph reads otherwise. opendataloader-bench
  unchanged on every document; the fabrication check and the gate documents' 541 tables
  unchanged.
- **Measured and not used**: joining an element's runs as one sequence's would, across any gap and
  any line — formatting 0.4823 but a heading drawn twice glued to itself
  (`text_multilang__bengali` 0.69 -> 0.56); joining only along one line, with no element —
  formatting 0.4788 and content 0.6735, wrapped lines left apart.

### A mark set right after a bold run stays inside its span (decision #83)

Folded into `markdown-blocks-v12` and `html-blocks-v12`, which no release carries yet, so no rule
id and no `profile_sha256` moves. The representation is unchanged; only where a span closes moves.

- **A mark — a run of punctuation alone, in no style of its own — set right after a bold run stays
  inside the span**, in both projections: `**necessary?**` rather than `**necessary**?`, and
  `**PAMPLONA –** text` rather than `**PAMPLONA** – text`. The writer holds the mark until the next
  text shows where the span closes. Before a space, a line's end, more punctuation or more of the
  span, the mark goes inside; where a letter or a digit follows it directly, the span closes before
  it, since CommonMark reads no closing marker set between punctuation and a letter. Nothing moves
  after an italic span or a script, nor a mark with a space in it or a character Markdown reads as
  inline syntax (`` \ ` * _ < > & | # ``): a `\` would escape the closing marker.
- **Why this piece**: of the 292 bold rules ParseBench failed under text already set bold, 86 were
  split across blocks, 84 lost only punctuation the page set in its text's weight, 72 sat in tables
  and 22 lost words. Its bold rule finds a phrase only inside one span, punctuation and all.
- **Measured** on ParseBench: semantic formatting 0.4732 -> 0.4771, 14 pages up and none down
  (`text_misc__ikea3` 0.32 -> 0.66, `text_simple__genius` 0.00 -> 0.45), 52 bold rules and 2 title
  rules more passing and none fewer; content faithfulness, tables, charts and visual grounding
  unchanged on every page; overall 48.06 -> 48.14. opendataloader-bench NID 0.8872 -> 0.8874, 7
  documents up and none down, and MHS 0.5893 -> 0.5894, 2 up; TEDS, the fabrication check and the
  gate documents' 541 tables unchanged.

### A run set a weight heavier than its page's text is bold (decision #82)

Folded into `page-observations-v4`, which no release carries yet, so no rule id and no
`profile_sha256` moves.

- **A run set a weight class or more heavier than the class most of its page's characters are set
  in is bold**, and both projections emphasise it: `Amplitude-Medium` names over a light text,
  `McKinseySans-Medium` over a regular one. Decision #64 read such a run as bold for the heading
  rule alone and left the run's own `bold` to what its font calls bold; ParseBench's ground truth
  reads it bold, as the reader decision #64 described does. The weight class is still not on the
  wire, and a run whose font states no weight is left as it is.
- **Why this piece**: of the 881 bold rules failing on ParseBench pages with Markdown, 291 sit under
  a run already bold where the page's structure splits the phrase, 289 on text the run list does
  not hold, 236 on text no signal marks bold, and 65 in faces whose name or descriptor states a
  weight heavier than their text — the one cause the census found with a single fix.
- **Measured** on ParseBench: semantic formatting 0.4646 -> 0.4732, 8 pages up and none down
  (`text_multicolumns__3cools` and `text_simple__chrissmass` 0.00 -> 1.00,
  `text_multicolumns__mckinsey` 0.00 -> 0.71); charts 0.1248 -> 0.1255, two pages up and none
  down; content, tables and visual grounding unchanged on every page; overall 47.87 -> 48.06.
  **The trade, taken by the owner**: opendataloader-bench NID 0.8876 -> 0.8872, 13 documents down
  (the largest 0.968 -> 0.941), and MHS 0.5895 -> 0.5893, 8 down, where its ground truth reads an
  arXiv paper's Medium author names and a chart's numbers set heavier as plain; TEDS, the
  fabrication check and the gate documents' tables unchanged.
- **Measured and not used**: emphasising only a heavier run that holds a letter, so a chart's
  numbers stay plain — ParseBench 48.02, and opendataloader-bench still 12 documents down for the
  author names.

### A bold line its column wrapped continues the bold line above it (decision #81)

Folded into `markdown-blocks-v12` and `html-blocks-v12`, which no release carries yet, so no rule
id and no `profile_sha256` moves.

- **A line of bold body text continues the bold line above it in its layout unit where its column
  wrapped it**, by decision #48's test for a label's lines: it starts where the first does, opens
  with no number or marker, follows a line that ends no sentence, and its first word would not have
  fit after the first line within the text below it. Joined by one space the two are one bold span
  — `**Notice of a public hearing held**` — which ParseBench's bold rule needs, since emphasis
  cannot cross the blank line between two blocks; bold lines set one under the other keep their
  lines, as a title line must stand alone to be read as one.
- **Two clauses more than a label's**: a line set in capitals over one that is not is a heading
  over its text, and a line ending in a hyphen keeps its line, since joined by a space it would
  write `Dupont- Steilacoom`, a space the page never set. Without the first a glossary's title
  joined its definition (`text_multicolumns__definitions` 1.00 -> 0.97); without the second
  content faithfulness lost 0.013 instead of 0.005, summed over its pages.
- Both projections share the join (`markdown::unit_continues`), its line break counted under
  `layout-unit-line-joins-v1` as a heading's is.
- **Measured** on ParseBench: semantic formatting 0.4603 -> 0.4646, 7 pages up and none down
  (`text_simple__allcaps` and `text_simple__minutes2` 0.21 -> 0.92, `text_simple__gando` 0.48 ->
  0.72); content faithfulness unchanged at 0.6716, 13 pages down by at most 0.0023 where a bold
  paragraph read whole is a sentence the ground truth splits — a trade the owner took; tables,
  charts and visual grounding unchanged on every page; overall 47.79 -> 47.87.
  opendataloader-bench NID one document up and none down, TEDS and MHS unchanged; the fabrication
  check and the gate documents' tables unchanged.
- **Measured and not used**: every run of consecutive all-bold blocks joined into one whatever
  wrapped it — semantic formatting 0.4603 -> 0.4510, 148 title rules down where stacked titles
  became one line.

### A run in a font that writes down the page carries no box (decision #80)

`text_box_rule` `advance-over-font-envelope-v1` -> `-v2`, so `profile_sha256` moves
(`sha256:4392b7d8…` -> `sha256:8f54887c…`). The last update in
[`docs/22-WORD-BOXES-SCOPE.md`](docs/22-WORD-BOXES-SCOPE.md) is the record.

- **A run shown in a composite font under `/Identity-V` keeps its text and gets no advance and no
  box** (`not_reported_by_reader`), declared under `font-widths-absent` with the reason. Such a font
  writes down the page: PDF 32000-1 §9.7.4.3 moves its pen by each glyph's vertical displacement,
  from `/W2` and `/DW2`, which this profile does not read. The reader advanced it along x by `/W`,
  the horizontal width, so the run's box lay across the page where its glyphs stack down it: a
  measured-looking box where no glyph is.
- **The pen does not travel over such a run's glyphs**, as over any code of no known width, so a
  later string in the same text object, with no new placement, is reported where the run starts,
  where the old advance put it that run's width to the right. The declaration says so.
- **Offered and not chosen**: `/W2` and `/DW2` read so the pen moves down the page, the box still
  absent; and the vertical metrics in full, the box built as a column.
- **Decision #78's tables stay under `/Identity-H`**, as the owner chose: a font under `/Identity-V`
  naming an Adobe collection, with no `/ToUnicode`, keeps its runs omitted and counted, and its
  message now gives that scope as the reason, since the box it named is gone.
- **No font in the 2,247 documents censused on 2026-10-18** (ParseBench, opendataloader-bench, the
  gate corpus) is under `/Identity-V`, so none of their artifacts can move but for its profile.

### A grid that holds no text, or that a chart's value axis rules, is no table (decision #79)

Folded into `stroke-ruled-v2`, which no release carries yet, so no rule id and no
`profile_sha256` moves. `docs/31-TABLE-TRACKS-SCOPE.md` §30 is the rule.

- **Rules with nothing written between them are ruling, not a table**: a stroke-ruled grid none of
  whose cells holds text is refused. A cell enclosing no text is still emitted empty where others
  hold some, as a printed worksheet's blank cells are.
- **A band every rule of which but one at most carries a number set on it just beside the band is
  a chart's gridlines**, refused: the number's baseline under its rule by a third of a row at most
  and its origin within two rows of the band's end, where a value axis sets its tick labels; a
  table's text sits between its rules. Every stroke-ruled table on ParseBench's chart pages was a
  chart's grid — empty, or holding piles of the chart's own printed values — and because the chart
  rules read only the runs no table holds, each also took the labels a chart rule would read.
- Both are declared under `stroke-ruled-table-candidate-refused`.
- **Measured** on ParseBench: 25 grids gone on 14 pages — 18 that held no text, 7 a value axis
  ruled — and no table changed on any other page; visual grounding 0.5642 -> 0.5644, one page up
  (`(Web_version)_E-Government_Survey_2024` p81 0.5 -> 0.6) and none down; tables, charts, content
  and formatting unchanged on every page; overall 47.78 -> 47.79. opendataloader-bench, the
  fabrication check and the gate documents' tables unchanged. The charts whose labels the grids
  held are not read by the chart rules — three-series line charts and paired bars are their own
  readings — and two bar charts printing no axis numbers keep their grids.

### A CJK font's CIDs read through Adobe's table for its collection (decision #78)

`cmap_data_version` `annex-d-encodings-4` -> `-5`, so `profile_sha256` moves. The CID-to-Unicode
row of [`vendor/README.md`](vendor/README.md) is the reasoning.

- **Adobe's CID-to-Unicode mappings are vendored**: `Adobe-Japan1-UCS2`, `Adobe-GB1-UCS2`,
  `Adobe-CNS1-UCS2`, `Adobe-Korea1-UCS2` and `Adobe-KR-UCS2`, unmodified, from
  `adobe-type-tools/mapping-resources-pdf` at `8c27856`, under Adobe's BSD-3-Clause licence
  (`vendor/adobe-mapping-resources-pdf/`, `NOTICE`). Each is embedded with `include_str!` and
  parsed, by the parser a document's `/ToUnicode` goes through, the first time a document needs
  it. The binary grows by 1.1 MB.
- **A composite font under `/Identity-H` with no `/ToUnicode`, whose `/CIDSystemInfo` names one of
  those collections, reads its CIDs through Adobe's table for it**, as PDF 32000-1 §9.10.2
  prescribes. Its runs were omitted and counted under `broken-font-encoding`, or its document
  refused where nothing else decoded. All 45 such fonts in the measured corpora are CID-keyed CFF
  programs, whose CIDs are the collection's by construction. A font naming any other collection —
  `Adobe-Identity`, a vendor's own — stays undecodable, and its message now names the five this
  profile carries.
- **Not under `/Identity-V`**: such a font writes down the page (§9.7.4.3), and this profile
  advances every pen across it, so a run read there would carry a box where its glyphs are not. Its
  runs stay omitted and counted, and its message says why. None of the 2,247 measured documents
  uses one.
- **Measured** on ParseBench: content faithfulness 0.6696 -> 0.6716, 4 pages up
  (`text_multilang__korean2` 0.00 -> 0.92); semantic formatting 0.4572 -> 0.4603, 3 up
  (`text_multicolumns__analysis` 0.48 -> 0.98); visual grounding 0.5606 -> 0.5642, 5 up
  (`Integrated_Report_2025_e` p2 0.05 -> 0.63, `fh_2025_004e` p6 0.16 -> 0.70); none down; tables
  and charts unchanged on every page; overall 47.61 -> 47.78. Every run those pages omitted for a
  CJK font is read — 1,447 on ten pages, and `text_multilang__korean2`, refused, reads 278 runs.
  `text_sparse__anex`, refused, now reads its folio, its other font's `/ToUnicode` holding a
  codespace and no mapping. opendataloader-bench, the fabrication check and the gate documents'
  tables unchanged.

### A heading holds thirty words at most (decision #77)

Folded into `type-size-v7`, which no release carries yet, so no rule id and no `profile_sha256`
moves. `docs/measurements/headings/README.md` §14 is the measurement.

- **A unit of heading lines past thirty words is a lede set in display type, and its lines are read
  as text**, where the document declares no author structure: words counted as the layout units
  read their lines (a word gap the page set by moving its pen counts), so a heading set letter by
  letter stays one word. The `headings-inferred-from-type` limitation counts only the lines still
  read as headings and says how many were read as text; a document with no such lede reads as
  before, byte for byte.
- **Why thirty, not twenty**: ParseBench's layout pages label every such passage text, but its
  formatting pages read a news deck or a pull quote as a title, and at twenty words four of them
  fell (`text_dense__topofthenews` 0.94 -> 0.83, `text_dense__leaflet`, El País, `chinese3`) for
  decks of 21 to 28 words, beside one grounding page down. At thirty, nothing falls.
- **Measured** on ParseBench: visual grounding 0.5582 -> 0.5606, 19 pages up and none down
  (`solvay-2023-ENG` p85 0.00 -> 0.33, `bd-sustainability-report-2024` p82 0.40 -> 0.60); tables,
  charts, content and formatting unchanged on every page; overall 47.56 -> 47.61.
  opendataloader-bench NID one document up and none down, TEDS and MHS unchanged; the fabrication
  check and the gate documents' tables unchanged. On the heading bounds' eleven documents,
  `cfpb-home-loan-toolkit`'s false headings 42 -> 38 (4.61% -> 4.17%) and its false labels six
  fewer, no right heading lost, every other document line for line.
- **Measured and not used**: a heading inside a figure region read as text — ParseBench's ground
  truth calls many infographic labels section headers, and grounding fell 0.5582 -> 0.5546 (32
  pages up, 50 down).

### A line drawn across no band is no line of the grid, and a label beside rows is one cell (decision #76)

Folded into `ruled-rects-v13`, which no release carries yet, so no rule id and no
`profile_sha256` moves. `docs/31-TABLE-TRACKS-SCOPE.md` §29 is the rule.

- **A line a grid draws across none of its bands is no line of it.** Where the document declares
  no structure, a grid read through its merged cells is read again without such a line — and
  without each one the next reading finds — and stands where every reading keeps the first one's
  outline. Most such lines are the edges of white fills; refused for them, `SERFF_TX_random_pages
  1` p824 and `FBLB-134215544` p110 read no table at all. This reverses `ruled-rects-v10`'s
  refusal of the line, whose test now reads the grid without it.
- **Not where the grid would lose a row, nor where a white fill on one of its panels drew the
  line.** Dropping a line the grid's own rectangles end on unmaps them: `SERFF_CA_random_pages 1`
  p2069 lost its header and first row (0.94 -> 0.49), so a grid whose outline changes keeps its
  refusal. White painted on a panel is a gap a reader sees: El País's front page parts its banner
  so, and read without it the banner was a 2 x 2 table of a teaser and two empty cells.
- **A label whose text holds half the rows it spans or fewer is one cell**, not a column the page
  left unruled: `SERFF_CA_random_pages 1` p2905's rate tables set "Preferred / 24 001 - 36000 /
  miles" on the first three of the 25 rows it spans, and were refused.
- **Measured** on ParseBench: tables 0.5631 -> 0.5682, 6 pages up and none down
  (`SERFF_TX_random_pages 1` p824 0.00 -> 0.89, `SERFF_CA_random_pages 1` p2905 0.17 -> 1.00,
  `FBLB-134215544` p110 0.00 -> 0.59); content, formatting, visual grounding and charts unchanged
  on every page; overall 47.46 -> 47.56. opendataloader-bench, the fabrication check and the gate
  documents' tables unchanged.
- **Measured and not used**: an outer line missing across only a grid's first or last band read
  as drawn — its pages failed next on another clause, and it moved five others; a fill repeating
  the fill beneath it exactly read as one rectangle painted twice rather than an inset — it
  restores p2069's header rule, which `ruled-rects-v11` and `-v12` together drop, but costs `Home
  Depot 10-k` p31 its contents box (0.39 -> 0.17).

### A rule drawn up to three points thick is one line (decision #75)

Folded into `ruled-rects-v13` and, for the shared clause, `stroke-ruled-v2`, which no release
carries yet, so no rule id and no `profile_sha256` moves. `docs/31-TABLE-TRACKS-SCOPE.md` §28 is
the rule.

- **A rectangle thin on one axis, past the lattice tolerance and up to three points, and longer on
  the other is a rule, read as the one line along its middle.** Its two edges stood further apart
  than one lattice line folds, so they bounded a sliver of a column or row nothing else draws, and
  the grid was refused for it: `SERFF_CA_random_pages 1` p2747 and p965, drawn in two-point rules,
  read no ruled table or a worse one.
- **A grid no cell of which is narrower than it has no columns**, and is no candidate: rows read
  as one box each, across rules that bound no cell of their own (`SERFF_TX_random_pages 1` p398,
  which the whitespace rule reads whole, read with its two thick rules as one line a 5 x 10 of
  full-width cells).
- **A ruled row's cells sharing three baselines or more hold rows the page did not rule**, where it
  asked four in five of the fewer cell's: a ruled header over rows left unruled, some of them
  empty in one column, read as one row (`SERFF_TX_random_pages 1` p414's vision plans).
- **Measured** on ParseBench: tables 0.5601 -> 0.5631, 3 pages up and none down
  (`SERFF_CA_random_pages 1` p2747 0.00 -> 0.83, p965 0.37 -> 0.87); visual grounding 0.5577 ->
  0.5582, one page up (`National Grid_ARA24` p12 0.38 -> 0.63, a panel no longer read as a ruled
  table); content, formatting and charts unchanged on every page; overall 47.39 -> 47.46.
  opendataloader-bench, the fabrication check and the gate documents' tables unchanged.
- **Measured and not used**: the guard first offered with the lever — a cell spanning columns
  whose words sit in separate columns is columns the page did not rule — refused
  `FBLB-134215544` p106's year headers (`Year:` over Amount, `2019` over %), 0.48 -> 0.17, and
  missed p398; the two clauses above replace it.

### A header set above a ruled table's top rule is its first row (decision #74)

Folded into `ruled-rects-v13`, which no release carries yet, so no rule id and no `profile_sha256`
moves. `docs/31-TABLE-TRACKS-SCOPE.md` §27 is the rule.

- **The rules start under the header, so the grid began at its first row of values**, and a reader
  keying records by the header found none: `SERFF_TX_random_pages 1` p1's schedule read
  `Supporting Document | Annual Report | ...` as its header. The lines just above a ruled table's top
  rule are now its first row where every clause holds: the document declares no structure (the
  inference reads the text's alignment, as the whitespace rule does); the grid's own first row is no
  header — no word over a column whose other cells hold numbers, most of them; the lines stand
  within two and a half ems of the rule, three at most, with no further line within a line's pitch
  above them; no table holds them; each word lies inside one column, a word drawn glyph by glyph
  being one; and they label two columns or more. Its cells span the columns from the header's ink
  to the rule and hold its runs.
- **Measured** on ParseBench: tables 0.5555 -> 0.5601, 8 pages up and none down
  (`SERFF_TX_random_pages 1` p1 0.45 -> 1.00, `FBLB-134215544` p10 0.40 -> 1.00 and p6 0.70 ->
  1.00); content, formatting, charts and visual grounding unchanged on every page; overall 47.30
  -> 47.39. opendataloader-bench NID 0.8874 -> 0.8876 and TEDS 0.5784 -> 0.5827, two documents up
  each and none down (`01030000000045`, `01030000000188`), one heading score up. The fabrication
  check and the gate documents' tables unchanged.
- **Measured and not used**: the census's first reading, without the first-row clause, put a
  table's title over six rate tables already headed inside their rules (1.00 -> 0.50); and without
  the word clause, a `Proposed` drawn glyph by glyph across a column line read as two labels.

### A box behind the page, and tables stacked on their own columns (decision #73)

Folded into `ruled-rects-v13`, which no release carries yet, so no rule id and no `profile_sha256`
moves. `docs/31-TABLE-TRACKS-SCOPE.md` §26 is the rule.

- **A rectangle spanning every face of the grid is its border, however far past the grid it
  reaches.** The face test counted a rectangle's span in the page's bands, so a box painted behind
  the whole page spanned more faces than a grid drawn in rules holds: it was no border, it covered
  every face, and the grid took its cells from the rectangles alone, which for rules are none. The
  test now counts grid faces, as its own executable spec
  (`tests::the_coverage_grid_is_the_per_pair_scan_by_another_route`) always stated it.
  `Victoria Secret 10-k` p1, the cover's 2 x 3 table of securities, read no table.
- **Tables stacked on their own columns are read apart.** The page's lattice is every rectangle's
  edges at once, so two tables one above the other read as one grid whose cells span columns only
  the other drew (`FBLB-134215544` p6, a rate table above a schedule, as one 9 x 10). Where the
  lattice's rows break at whitespace into blocks, two neighbouring ones each drawing a column line the other does
  not, the page's lattice is now refused and its rectangles read group by group; the refusal,
  `tables stacked on their own columns`, is the page's only where no group's grid stands. A block
  drawing a subset of its neighbour's lines is no other table: a heading or total row spanning the
  columns, rows drawn apart on one table's columns.
- **Measured** on ParseBench: tables 0.5506 -> 0.5555, 6 pages up and 1 down (`Victoria Secret
  10-k` p1 0.00 -> 1.00, `JNPR.2011.page_82` 0.05 -> 0.72, `FBLB-134215544` p6 0.12 -> 0.70);
  content, formatting, charts and visual grounding unchanged on every page; overall 47.20 -> 47.30.
  opendataloader-bench NID 0.8849 -> 0.8874 and TEDS 0.5426 -> 0.5784, three documents up each and
  none down (`01030000000081`, `083` and `127`, TEDS 1.00 each); headings unchanged. The
  fabrication check and the gate documents' tables unchanged.
- **The trade**, put in the offer and taken by the owner: `Coca Cola 10-k` p107 0.095 -> 0.082. Its
  upper table, shaded in full-width bands, had been divided only by the lower table's column lines.

### A table ruled in single strokes and divided by vertical ones (`stroke-ruled-v2`, decision #72)

`table_detection.stroke_ruled` moves `stroke-ruled-v1` -> `-v2`, so `profile_sha256` moves.
`docs/31-TABLE-TRACKS-SCOPE.md` §25 is the rule.

- **A row drawn as one stroke is a rule-row.** A table ruled across its rows in single strokes and
  divided by vertical ones drew no row of two abutting segments, so `-v1` formed no band and the
  page reported no candidate at all: `Goldman Sachs 10-k` pages 411, 432 and 433 read no table.
- **A band's columns are also the vertical strokes run across the whole of it**, strictly between
  its ends; a stroke crossing only part of the band divides nothing.
- **A band one of whose rows is a single stroke stands only where** it holds no form field's
  widget, no ruled row of it holds rows the page did not rule (the ruled rule's own clause, now
  `tables::rows_not_ruled`), and no line of text set on two or more of its columns, three runs to a
  column at most, stands within a row's height above or below it. Each refusal is declared under
  `stroke-ruled-table-candidate-refused`; a refused band moves no table id.
- **Measured** on ParseBench: tables 0.5444 -> 0.5506, 4 pages up and none down (`Goldman Sachs
  10-k` p411 and p432 and `Layout with Boxes and text` p1, 0.00 -> 1.00); visual grounding
  0.5575 -> 0.5577, one page up; content, formatting and charts unchanged on every page; overall
  47.07 -> 47.20. opendataloader-bench NID 0.8838 -> 0.8849 and TEDS 0.5301 -> 0.5426, one document
  up each. The trade, taken by the owner: `01030000000182`'s heading score 0.5027 -> 0.5025. The
  fabrication check and the gate documents' tables unchanged.
- **Measured and not used**: the band without step 8's clauses (4 pages down, a heads-only ruled
  table reading its two ruled rows and losing 22), and without the form clause (a W-9's address
  boxes read as a table on the gate documents). `Goldman Sachs 10-k` p433 stays unread: its two
  wrapped paragraphs side by side read as rows the page did not rule.

### A run is placed in a ruled cell where its first glyph stands (decision #71)

Folded into `ruled-rects-v13`, which no release carries yet, so no rule id and no `profile_sha256`
moves. `docs/31-TABLE-TRACKS-SCOPE.md` §24 is the rule.

- **The ruled rule places a run by its first inked character**: its origin moved past its leading
  whitespace by the pen's own advances, where its travel runs forward along the page's x and its
  codes are its characters one for one. A page that sets a word apart by widening the space before
  it (`Tw`) draws ` None` from where the figure before it ended — its origin in the column before,
  its ink in its own — and the two values read as one cell. The run's locator is untouched, and
  the stroke-ruled and alignment rules read origins as before.
- **Measured** on ParseBench: tables 0.5405 -> 0.5444, 9 pages up and none down
  (`SERFF_CA_random_pages 1` p1800 0.35 -> 1.00, `DS5795A-06` p13 0.35 -> 0.85); content,
  formatting, charts and visual grounding unchanged on every page; overall 46.99 -> 47.07.
  opendataloader-bench, the fabrication check and the gate documents' tables cell for cell
  unchanged.
- **Found on the way**: the same widened space inside a run (`683.0 8.8`, a header's `rage ELR*`)
  straddles two cells, which placement cannot mend: 377 such runs on 24 table pages. Placing the
  whitespace rule's runs the same way was measured and not used (+0.0005, 4 pages down).

### A table open at its sides is a ruled table (`ruled-rects-v13`, decision #70)

`table_detection.ruled` moves `ruled-rects-v12` -> `-v13`, so `profile_sha256` moves.
`docs/31-TABLE-TRACKS-SCOPE.md` §23 is the rule.

- **An outer line is drawn across a row its rules close.** A table ruled across its rows and
  between its columns but never down its sides draws no outer column line, and every grid it
  implied was refused for a line not drawn end to end. Where the rules above and below a row both
  run out to the side, the grid is open there, not undrawn: no line is supplied, and a row whose
  rule stops short stays undrawn. Only for a grid traced whole; one read through merged cells keeps
  its sides as `-v12` asked them.
- **A rule another rectangle ends on part-way along it is no underline.** Such a table's top and
  bottom borders meet nothing at their ends, and `-v12` left them out of the grid as decoration
  though its column rules end on them. Nothing ends on an underline.
- **Measured** on ParseBench: tables 0.5326 -> 0.5405, 7 pages up and none down (six pages of one
  catalogue's tables, 0.00-0.63 -> 0.84-0.97); content, formatting, charts and visual
  grounding unchanged on every page; overall 46.83 -> 46.99. opendataloader-bench and the
  fabrication check unchanged. The gate documents with their trees stripped gain two real tables,
  `nist-sp-800-161r1` p53 and its continuation on p54, and lose none.
- **Found on the way** (the census behind it): a line-based detector run out of tree as an
  instrument scores higher than ours on 96 of the 503 table pages; taking the better of the two on
  each page would read 0.611. Of that gap, 0.045 lies on pages whose ruled grid was refused for a
  line not drawn end to end, 0.023 of it an outer line.

### A header set further off its table is its header (`whitespace-tracks-v15`, decision #69)

`table_detection.tracks` moves `whitespace-tracks-v14` -> `-v15`, so `profile_sha256` moves.
`docs/31-TABLE-TRACKS-SCOPE.md` §22 is the rule.

- **A header's first line may stand two and a half rows' pitch above its table** — three ems —
  where `-v7` allowed two; the lines above it still climb a row and a half at most. A rate table's
  column names, set off its rows by a rule and its padding, were bold paragraphs over a table
  headed by its first row of figures.
- **Measured** on ParseBench: tables 0.5313 -> 0.5326, 5 pages up and none down
  (`SERFF_CA_random_pages 1` p316 0.08 -> 0.66); content, formatting, charts and visual grounding
  unchanged on every page; overall 46.81 -> 46.83. opendataloader-bench, the fabrication check and
  the gate documents' tables cell for cell unchanged.
- **Found on the way** (the census behind it): of the tables whose records fail, 148 have their
  ground truth's column headers just above ours, and the band stops there for many small reasons;
  marking header rows `<th>`, tried in the adapter alone, is worth +0.004 at best.

### Words a page set apart by moving its pen are one block (decision #68)

Folded into `markdown-blocks-v12` and `html-blocks-v12`, which no release carries yet, so no rule id
and no `profile_sha256` moves.

- **The runs of one layout unit on one line join across the gap between them**, with one space, in
  both projections, counted under the new structural erasure `layout-unit-gap-joins-v1`
  (`LAYOUT_UNIT_GAP_JOINS`, re-exported, in both draft schemas). A page that places each word by
  moving its pen draws no space between them, the reader's `TJ` rule has none to read, and the ink
  joins break at every gap a word space wide, so such a page projected one word per block: 71 of
  ParseBench's text pages were mostly one-word blocks, OCR text layers among them, and a staff
  report of 431 blocks is now 35. Another unit's run, another line's, one drawn before or set over
  the run before it, and a run with no unit still start a block.
- **Measured** on ParseBench: semantic formatting 0.4512 -> 0.4572, 15 pages up and none down
  (`text_simple__staffrepport` 0 -> 0.54, `text_simple__revision` 0.39 -> 0.81); tables, charts
  and visual grounding unchanged on every page; overall 46.70 -> 46.81. opendataloader-bench MHS
  0.5872 -> 0.5895, 4 documents up and none down, NID up on 5 and down on none; the gate documents'
  tables unchanged.
- **The trade, taken by the owner**: content faithfulness 0.6700 -> 0.6696, 28 pages up and 87
  down — most on OCR text layers, by 0.035 at most on a page, and 0.012 at most elsewhere. The
  scorer reads a page's sentences from its lines of two words or more, so one-word blocks hid an
  OCR layer's misreads, and inline mathematics its ground truth writes otherwise, from it; joined
  lines show them. Measured and not used: the join bounded at the line's height (formatting
  0.4569: `Item 1.` and `Business`, a tab apart, were two titles again).

### A line read where the reading order reads it, and its words where the page set them apart (`line-units-v5`, decision #67)

`layout_unit_rule` moves `line-units-v4` -> `line-units-v5`, so `profile_sha256` moves.

- **A line is read where the reading order reads it.** On a page the reading order did not divide,
  a line was every run on its baseline across the page, read where its first run was: a paragraph
  whose baselines a byline or a caption in the next column shares was read where that column was,
  and fell into several units (a ten-line newspaper paragraph read as five). Each line is now cut
  into its pieces before any unit is read, and a line as the units read it is the pieces of one
  line that follow each other in reading order.
- **A word gap the page set by moving its pen reads as a space** where the rule reads a line's
  text: wherever two runs' boxes stand a tenth of the line's height apart or more. A bullet set
  apart by its position, with no space drawn after it, now opens a list item, and the hard-break
  cut reads a line's first word as a word rather than as the whole line.
- **Measured** on ParseBench: visual grounding 0.5435 -> 0.5575, 119 pages up and 8 down; content
  one page up by 0.0003; tables, charts and formatting unchanged on every page; overall 46.42 ->
  46.70. opendataloader-bench, the fabrication check and the gate documents' tables unchanged.
- **The trade, taken by the owner**: the line spanning two columns gave each unit a far right edge,
  and that edge cut some units by accident — a contents list's entries (`Marico_Annual_Report_FY24`
  p4, twice in the set), a paragraph's last line, a label's — which now join; a bullet list the
  ground truth keeps as one block (`entire-full-report-basf-ar24` p17) is a unit per bullet; and a
  chart's labels join the text beside them, so its picture holds no text.

### A line chart's printed values read as its table (`point-labels-v1`), and a panel's title names its numbers (`bar-labels-v3`), decision #66

A new profile field, `table_detection.lines` = `point-labels-v1` (office profiles:
`not-run-for-this-format`), and `table_detection.charts` `bar-labels-v2` -> `-v3`, so
`profile_sha256` moves. `docs/32-CHART-LABELS-SCOPE.md` §8 and §9 are the rules.

- **A line chart that prints a number at each point is a table**: a stroked line rising left to
  right, or a run of three or more small marks of one colour, is a series; each number goes to the
  one point it is set over, under or beside, unless another series' point stands nearly as near; a
  year is never a value; a series keeps its numbers where six points in ten carry one and a higher
  point never carries a smaller number; its categories are the first row of labels under the plot.
  Series sharing that row are one table, each named by its legend swatch (a small mark or a short
  stroke of its colour) or, alone, by the title over it. A value is never read off a point's
  height.
- **The interpreter carries the stroke colour** (`G`, `RG`, `K`, `SC`, `SCN`, reset by `CS`, saved
  by `q`) and records each stroked subpath's points and each small filled mark with its colour;
  only the line rule reads them.
- **`bar-labels-v3`**: the title over a chart names the one series that prints numbers, whatever
  else is drawn beside it — a progress bar's track no longer leaves its numbers unnamed.
- **Measured** on ParseBench: charts 0.1184 -> 0.1248, 7 pages up and none down (`She-figures` p88
  and `E-Government_Survey` p78 0 -> 1.0); tables, content, formatting and visual grounding
  unchanged on every page; overall 46.29 -> 46.42. No line table on a table or text page; the gate
  documents' tables unchanged.
- **The trade, taken by the owner**: opendataloader-bench `01030000000078`'s line, read right
  against its drawing, reorders that document's labels — its NID 0.8786 -> 0.8099 and TEDS 0.8667 ->
  0.7086 (bench NID 0.8841 -> 0.8838, TEDS 0.5339 -> 0.5301), as decision #42's bar tables did.

### A heading's section number and its title are one line, and a label's lines one block (decision #65)

Folded into `markdown-blocks-v12` and `html-blocks-v12`, which no release carries yet, so no rule id
and no `profile_sha256` moves.

- **A heading's section number takes the title it opens**: a numbered heading set with a tab
  between its number and its title — `2.1.2` then `Open Source Software Tools`, `1.1` then `The
  software architecture of an AI agent` — was two headings, the gap wider than any word gap the
  ink joins bridge. Both projections now join the title to the number with one space where both
  are inferred headings of one level on the one line the heading rule read, the open block is the
  number or marker alone (`2.1.2`, `I.`, `A.`, a bullet), and the title is drawn after it and holds
  a letter. Counted as the new structural erasure `heading-number-joins-v1`. Two headings that
  share a baseline with nothing numbering one of them — a bilingual page's `INTRODUCTORY NOTE` and
  `NOTE INTRODUCTIVE` — stay two.
- **A label's lines are one block**: a label set on several lines its column did not wrap kept
  each line as a block of its own; its lines now stay lines, each bold as before, in one block —
  `**IN THE MATTER OF THE**` over `**PETITION OF Erika Kristina**` — counted under
  `layout-unit-line-joins-v1`. A label its column wrapped is still written on one line (decision
  #48).
- **Measured** on ParseBench: semantic formatting 0.4402 -> 0.4512, 20 documents up and none down;
  content faithfulness 0.6695 -> 0.6700, 9 pages up and none down; tables, charts and visual
  grounding unchanged on every page; overall 46.06 -> 46.29. opendataloader-bench MHS 0.5854 ->
  0.5872, one document 0.6762 -> 0.8680 and its NID up, none down; the gate documents' tables and
  the heading bounds unchanged.
- **Measured and not used**: joining every run of a heading line across any gap (overall 46.40)
  welds runs that only share a baseline — two columns' headings, a folio's numbers, a table's
  column headers, text a page draws twice — and moved 13 content pages and one formatting page
  down; writing every label's lines with line breaks, wrapped ones included, lost 10 formatting
  documents, the title hierarchy reading a title line by line.

### A line set a weight heavier than its text is read as a bold one (`type-size-v7`, decision #64)

`heading_inference_rule` moves `type-size-v6` -> `type-size-v7`, so `profile_sha256` moves.

- **A heading set a weight heavier than its text is set apart as a bold one**: 320 of the section
  headers ParseBench's visual grounding finds and this engine read as text are short lines set
  within 15% of the text's size in no bold face, 258 of them in a face other than the text's —
  commonest the text's own family a weight heavier, `NewFrank-Medium` over `NewFrank-Light`. The
  bold clause read a face bold only from a weight class of 600. Each font's weight class is now
  read — its descriptor's `/FontWeight`, its embedded program's `OS/2` class, or a weight word in
  its name's style (`-Medium`, `,Bold`, URW's `-Medi`) — and a run set a class or more heavier than
  the class most of its page's characters are set in counts as bold for the bold clause and the
  label tier. The run's own `bold` does not move, so no projection emphasises it, and the class is
  never on the wire.
- **The trade, taken by the owner**: the `#` headings of the eleven tagged documents read as under
  `-v6`, line for line, but the label tier reads 20 more lines on `cfpb-home-loan-toolkit`, 12 of
  them against its tags. Against ParseBench's ground truth it reads 199 more section headers as
  headings and 49 text elements as headings they are not — a report's navigation tabs set in its
  heading face, a list of values set a weight up.
- **Measured** on ParseBench: visual grounding 0.5367 -> 0.5435, 43 pages up and 18 down; content
  faithfulness 0.6696 -> 0.6695, one page down 0.028 where a heading broken after a hyphen became
  two `#` lines (`Care throughout the COVID-` over `19 pandemic`); formatting, tables and charts
  unchanged on every page; overall 45.92 -> 46.06. opendataloader-bench MHS 0.5457 -> 0.5854, 6
  documents up and none down; NID up on 5 documents and down on none, 0.8841 at four places; TEDS
  and the gate documents' tables unchanged.

### A bold body set as display type keeps its text's labels (`type-size-v6`, decision #50)

`heading_inference_rule` moves `type-size-v5` -> `type-size-v6`, so `profile_sha256` moves.

- **Where the body em is a size set mostly bold, bold lines are read against the text's size**: a
  statement opening the page, set larger than its text and running on ten lines or more, is the
  largest common size, and set mostly bold it closed the bold clause's guard, so the text's labels
  went unread — `Reporting Period` and `Restatements` under a bold statement of purpose. The bold
  clause and the label tier now read against the largest common size not set mostly bold, and the
  guard asks that size; where every common size is bold, as on a deck whose prose is bold, the
  clause withdraws as before. The size clause and the ranks still read the body em.
- **The heading bounds cannot see it**: none of the eleven tagged documents has such a body, and
  they read as under `-v5`, line for line. Against ParseBench's ground truth it reads 281 more
  section headers as headings and 39 text elements as headings they are not — slide decks' bold
  names over their job titles — and the owner shipped it with that trade.
- **Measured** on ParseBench: visual grounding 0.5173 -> 0.5252, 32 pages up and 5 down;
  semantic formatting 0.4347 -> 0.4356, 3 documents up and none down; content faithfulness 0.6633,
  3 pages down by at most 0.002; tables and charts unchanged on every page; overall 44.24 -> 44.42.
  opendataloader-bench MHS 0.5481 -> 0.5454, one document 0.4082 -> 0.1134 where seven bold lines
  standing apart became headings; NID and TEDS unchanged, one document's NID up.

### A bold line at the head of its text is a label (`type-size-v5`, decision #47)

`heading_inference_rule` moves `type-size-v4` -> `type-size-v5`, so `profile_sha256` moves. The
draft schema lets `inferred_heading_level` be 7, folded into the unreleased representation 0.8.0.

- **A line the bold clause would read but for standing apart is a label**: a bold line at the body
  size set tight over the lines it names — `Contact person:`, `Loan terms` — of at most 60
  characters, whose text no three lines of the document share. It is read at
  `inferred_heading_level` 7, below every ranked level, and `headings-inferred-from-type` counts it
  apart. New engine fixture `heading-label-line`.
- **Both projections write a label as the bold line it is, never with `#`**, and a label set on two
  lines keeps both; a heading of levels 1 to 6 set on two lines is still joined. No projection rule
  id moves: no record before `-v5` carried a level past six.
- **A label its column wrapped is one line** (decision #48, folded into `markdown-blocks-v12` and
  `html-blocks-v12`): its second line starts where the first does, opens with no number or marker,
  follows a first line that ends no sentence, and its first word would not have fit after the first
  line within the text the label heads — the body lines below it that start where it starts. A
  newspaper column's `NOTICE OF PUBLIC` over `HEARING` is one label; `ARTICLE 11` over `DIVIDEND
  EQUIVALENTS` and a centred title's lines stay two. ParseBench semantic formatting 0.4310 ->
  0.4347, 8 documents up and none down; content faithfulness unchanged at 0.6633, 8 pages down by
  at most 0.001, each a joined title the scorer reads as a sentence its ground truth lacks;
  grounding, tables and charts unchanged on every page; opendataloader-bench byte-identical.
- **The heading bounds count labels apart** (`docs/28-HEADINGS-SCOPE.md` §7.5, amended by the
  owner): the `#` headings are where `-v4` left them, 0.00%..4.61%; on the eleven tagged documents
  the label tier fires on 719 lines, 375 the author tagged as headings and 340 against the tags —
  section labels their producers tagged `/P`, and contents entries.
- **Measured** on ParseBench: visual grounding 0.4933 -> 0.5115, 111 pages up and 38 down;
  content, formatting, tables and charts unchanged on every page; overall 43.43 -> 43.79.
  opendataloader-bench: all 200 Markdown files byte-identical.

### Bold and italic as the font program states them, and fill-then-stroke read as bold (`page-observations-v4`)

`observation_rule` moves `page-observations-v3` -> `page-observations-v4`, so `profile_sha256`
moves.

- **A run's font is also bold or italic where the program it embeds says so**: an `OS/2` weight
  class of 600 or more, or — with no `OS/2` table — `head`'s macStyle bold bit; the italic or
  oblique bit for italic. Read with `skrifa`, as the program's ink metrics already are. A subset
  font's dictionary often names no weight its program states. A bare CFF or Type 1 program is not
  read for it, and nothing is estimated from stem widths or outlines.
- **A run painted fill-then-stroke — text rendering mode 2 or 6 — is bold**: it is how a writer with
  no bold face of a font draws one. A stroke alone (mode 1) is an outline and is not. New engine
  fixtures `font-program-bold` and `synthetic-bold-fill-stroke`.
- **Measured** on ParseBench: semantic formatting 0.4080 -> 0.4296, 17 documents up and none down;
  every other dimension unchanged on every page; overall 43.00 -> 43.43. opendataloader-bench: MHS
  0.5467 -> 0.5481, NID 0.8839 -> 0.8838 (newly bold runs gain `**`). Heading bounds unchanged.

### A line its author broke early ends its unit (`line-units-v3`)

`layout_unit_rule` moves `line-units-v2` -> `line-units-v3`, so `profile_sha256` moves.

- **A unit of body text is cut before a line whose first word, with its space, would have fit twice
  over** between where the line above ends and the unit's widest piece's right edge: the measure did
  not break that line, so its author did — the end of a paragraph, an entry of a contents list, an
  item of a list set without markers. `-v2`'s cut read only a line ending ten of its heights short.
  A heading unit is not cut, so the projections still join a heading set on two lines. New engine
  fixture `units-contents-list`.
- **Measured** on ParseBench: visual grounding 0.4824 -> 0.4933, 72 pages up and 49 down; content,
  formatting, tables and charts unchanged on every page; overall 42.78 -> 43.00. opendataloader-bench
  unchanged. The same test the other way — a wrapped line joining across a looser gap — was measured
  and refused (0.4771).

### Figure regions: paths a page paints, read as one drawing (decision #46)

The representation gains a tenth member, `figures`, so `schema_version` moves 0.7.0 -> 0.8.0 and
the Python and Node packages read 0.8.0; the profile gains `figure_rule` and `capabilities.figures`,
so `profile_sha256` moves.

- **A drawing a page paints with paths is a figure region** (`figure-regions-v1`,
  `docs/34-FIGURE-REGIONS-SCOPE.md`): every path a fill or a stroke paints, on the page and in the
  forms it draws, less any covering 80% of the page or more, clustered wherever their boxes come
  within 3 points across and down. A cluster is a region where it holds 3 paths or more, covers
  0.1% to 80% of the page, has less than half its area inside any one table, and holds no baseline
  of more than 60 characters. Each is a `FigureRecord` — its page, its box within the page,
  `Computed` and the rule id — on a document that declares no author structure. **A region claims
  no text**: its runs stay nodes, in reading order, and neither projection writes it. The office
  profiles name the rule `not-run-for-this-format` and declare `figures-not-detected`.
- **Measured** on ParseBench: visual grounding 0.4708 -> 0.4824, 73 pages up and 3 down by at most
  0.036 — running heads drawn as bands of tabs that the ground truth boxes as page headers; content,
  formatting, tables and charts unchanged on every page. The adapter labels each record `Picture`.
- **A panel holding prose joins no drawing** (folded into `figure-regions-v1`, which no release
  carries): a path whose box holds a baseline of more than 60 characters — the length the cluster
  clause already reads as prose — is a panel text is set on, and is left out before clustering, so
  the drawings set on it beside the text are regions of their own instead of one region the size of
  the panel. Visual grounding 0.5115 -> 0.5156, 25 pages up and 3 down by at most 0.045, each a
  running head drawn as a band; content, formatting, tables and charts unchanged on every page;
  opendataloader-bench byte-identical. The gate documents' tree-stripped copies carry 248 regions
  where they carried 208, 28 of the new ones row bands in a table column
  (`docs/34-FIGURE-REGIONS-SCOPE.md` §6.1 and §7).
- **A region's floor is half a thousandth of the page** (folded into `figure-regions-v1`): it was a
  thousandth, and line-drawn icons set beside a line of text fell under it. Visual grounding 0.5156
  -> 0.5174, 17 pages up and none down; every other dimension unchanged on every page;
  opendataloader-bench and the committed fixtures' records byte-identical. Lower floors were
  measured and admit the rules a page draws in pieces (§6.2).

### Scans, through an OCR pass outside the engine (decision #45)

- **The ParseBench adapter reads scans through an opt-in OCR pass** (`ETHOS_BENCH_OCR=1`): where
  ethos reads no text from a PDF, or refuses it because no font states its characters, the pages
  are rasterized (Ghostscript, 300 dpi) and read by Tesseract (`ETHOS_BENCH_OCR_LANG`, default
  `eng`) into a PDF whose invisible text layer ethos extracts; an image file ethos does not take
  goes to Tesseract directly. The engine is unchanged and stays OCR-free (North Star #11).
- **Measured** as *ethos + OCR pass*: content 0.6633 -> 0.7747, formatting 0.4080 -> 0.4167, visual
  grounding 0.4708 -> 0.4922, tables 0.4833 -> 0.4882, charts unchanged; 137 pages up, none down;
  overall 42.55 -> 45.47. Engine-only numbers stay the headline.

### A `/ToUnicode` entry that names no character (decision #44)

`text_code_rule` moves `declared-font-codes-v3` -> `declared-font-codes-v4`, so `profile_sha256`
moves.

- **A `/ToUnicode` entry whose destination is no character leaves its codes unmapped** instead of
  refusing the whole map: an unpaired surrogate, or a `bfrange` stepping onto one or past
  U+10FFFF. Tesseract writes `<0000> <FFFF> <0000>`, which steps through U+D800..DFFF, so every
  PDF it made was refused. A run holding such a code is omitted and declared under
  `broken-font-encoding`, as any unmapped code's run is. Hex that does not parse, a destination
  that is not whole UTF-16 code units, an inverted or truncated range still refuse the map.
- **Measured** on ParseBench: four refused pages read — charts 0.1002 -> 0.1019, visual grounding
  0.4707 -> 0.4708, nothing else moving; overall 42.51 -> 42.55. opendataloader-bench and the gate
  documents: the same text, tables and limitations on all 208 documents.

### A grid's decoration, left out of it (`ruled-rects-v12`)

`table_detection.ruled` moves `ruled-rects-v11` -> `ruled-rects-v12`, so `profile_sha256` moves.

- **Within one group's rectangles, two kinds of decoration are left out before the grid is read.**
  A fill painted over paint of its own colour — a cell's padding over its background, whose edges
  no reader sees — cut columns of padding that hold no text, and the group's grid was refused as a
  split the text does not make. A rule neither of whose ends meets another rectangle — an
  underline — drew a segment inside a cell, and the grid was refused as a line stopping part-way
  into one. The page-wide lattice reads what it read before.
- **Only on a document that declares no author structure.** Where the document's tree says where
  its tables are, a grid read through its decoration takes a declared table's place in the
  pairing: measured on the tagged gate documents, combined micro recall fell 474‰ -> 386‰ while
  the geometric recall rose 7‰ -> 249‰. There a group is read as `ruled-rects-v11` read it, and
  the gate documents read as before.
- **Measured** on ParseBench: tables 0.4578 -> 0.4833 (18 pages up, 1 down: `SERFF_CA` p2069 1.0
  -> 0.94), charts 0.0984 -> 0.1002, visual grounding 0.4698 -> 0.4707, content and formatting
  unchanged, no page falling on any of them; overall 41.95 -> 42.51.
  opendataloader-bench TEDS 0.4322 -> 0.4949 and NID 0.8825 -> 0.8839, three documents up, none
  down, no table where the ground truth holds none. On the eight gate documents with their trees
  stripped, 34 tables grow, 21 are new and 12 fragments are gone into the whole tables that replace
  them — `nist-sp-800-161r1`'s
  control matrices with their headers (p174's five whitespace fragments are one 48 x 7 table),
  revision histories, `nist-sp-800-37r2`'s RMF task tables, and `nist-sp-800-171r3` p110's PM rows
  that decision #43's text lost a table for — and one follows the two columns its page draws.

### A rectangle painted twice, read once (`ruled-rects-v11`)

`table_detection.ruled` moves `ruled-rects-v10` -> `ruled-rects-v11`, so `profile_sha256` moves.

- **Within one group's rectangles, exact duplicates are one rectangle.** A producer that fills a
  cell and strokes it in two paths, or paints a joint twice, lays one rectangle down twice; read as
  two, both claimed the cell's slot, the cross-check found it owned twice, and the grid was refused.
  Never on the page-wide lattice: there the duplicates' refusal is what leaves a page of boxed goal
  cards (`2024-Ford-Integrated-Sustainability-and-Financial-Report` p16) to the group guards, and a
  page-wide dedup read it as a 15 x 9 table.
- **Measured** on ParseBench: tables 0.4502 -> 0.4578, five pages up and none down —
  `SERFF_TX` p1045 and p300 0 -> 1.0, `FBLB-134215544` p11 0 -> 0.93, p5 0.31 -> 1.0 (its three
  stacked tables now read one per group), p8 0.67 -> 0.87. Every other dimension,
  opendataloader-bench and the gate documents' 533 tables unchanged. Overall 41.79 -> 41.95.

### Merged cells in a line-drawn grid (`ruled-rects-v10`)

`table_detection.ruled` moves `ruled-rects-v9` -> `ruled-rects-v10`, so `profile_sha256` moves.

- **A group's grid whose interior lines stop at merged cells is read with those cells merged.**
  `-v9` accepted a grid by its lines only where every line ran end to end, so a heading row across
  every column — which breaks every column line across that row — refused the table: *"column
  boundary 1 of 7 is not traced end to end"*. For one group's rectangles (never the page-wide
  lattice, so `-v8`'s guards still ask after every grid it yields) an interior line's segment
  across one band is now drawn or not, and the faces either side of an undrawn segment are one
  cell. Only where every other line is drawn end to end, every interior line across one band at
  least, no segment is drawn inside the rectangle a cell so formed spans, and no cell spanning rows
  holds, in two of them, a line on the baseline of text in a one-row cell beside it — that is a
  column the page left unruled, not a merged cell. A rectangle a fill alone painted white draws
  none of those lines: on white paper it draws nothing a reader sees.
- **The ParseBench adapter reads a table holding a merged cell from the engine's HTML projection**
  (`docs/measurements/parsebench/ethos_bench.py`). GFM has no `rowspan` or `colspan`, and the
  pipe-to-HTML conversion every local provider uses flattened the merge out; every other table is
  converted as before.
- **Measured** on ParseBench with the benchmark's own scorer: tables 0.4148 -> 0.4410 with the
  adapter unchanged (34 pages up, 5 down), 0.4502 with it (44 up, 8 down; the adapter alone moves
  `-v9` to 0.4160) — the European Medicines Agency's research-needs tables, a focus-area row across
  each, 0 -> 0.93–1.0 on nine of their eleven pages and 0.33 on a tenth. Visual grounding 0.4695 ->
  0.4698; content, formatting and charts unchanged, no page falling. opendataloader-bench and the
  eight gate documents' 533 tables unchanged. Overall 41.08 -> 41.79.

### Text a font's declared map leaves out, read through the font (decision #43)

`text_code_rule` moves `declared-font-codes-v2` -> `declared-font-codes-v3` and
`table_detection.ruled` `ruled-rects-v8` -> `ruled-rects-v9`, so `profile_sha256` moves.
`docs/33-UNMAPPED-CODES-SCOPE.md` is the rule.

- **`Q` restores the text state.** The font, size, spacing, scaling, leading, rise and rendering
  mode are part of the graphics state (PDF 32000-1 §9.3.1), and `Q` left them as they stood: a font
  a producer set inside `q … Q` for one space decoded every string after it, through a `/ToUnicode`
  that maps none of their codes, and the runs were omitted. On the eight tree-stripped gate
  documents 8,261 runs were omitted; now none is.
- **A code the declared map leaves unmapped is read through what the font itself states**: its
  `/Differences` glyph name by the Adobe Glyph List specification's rules that need no list
  (`uniXXXX`, `uXXXX`, components joined by underscores, a suffix after a full stop dropped), or an
  embedded TrueType program's Unicode cmap and glyph names — a composite font's CID through its
  `/CIDToGIDMap` under an identity encoding, a symbolic simple font's code through its symbol cmap.
  Never the base encoding's table, never a control or private-use value, and never for a code the
  declared map answers. Each such run is declared under the new `unmapped-codes-read-from-font`.
- **`ruled-rects-v9`**: `-v8`'s clause against rows the page did not rule asked any two cells of a
  row; two cells of wrapped prose beside a one-line label share their baselines too, and once their
  text was read a ruled table lost its grid. It now asks every cell of the row that holds text.
- **Measured** on ParseBench, with the benchmark's own scorer: tables 0.4092 -> 0.4148, charts
  0.0977 -> 0.0984, content 0.6627 -> 0.6633, formatting 0.4063 -> 0.4080, visual grounding 0.4687
  -> 0.4695 (overall 40.89 -> 41.08). Omitted runs across its 2,037 documents 21,600 -> 10,895; 5,511
  runs are read through the font, 2,656 of them on a table page refused whole before. opendataloader-bench NID 0.8819 -> 0.8825, TEDS 0.4283 -> 0.4322,
  MHS 0.5458 -> 0.5467, no document falling. On the eight tree-stripped gate documents 18 tables
  grow and 8 are new, rows a dropped run used to break; two are lost — `nist-sp-800-171r3` p110's
  PM rows, a table before only of broken text, and `nist-sp-800-161r1` p239's questionnaire, whose
  blank answer column holds no letter once its neighbour's glyphs are placed where the document
  places them (`docs/33-UNMAPPED-CODES-SCOPE.md` §3). The Farsi and Hindi pages lose content score with their
  characters now right: those scripts are drawn in visual order, and runs are read in drawing order.

### A grid read among the page's other ink (`ruled-rects-v8`)

`table_detection.ruled` moves `ruled-rects-v7` -> `ruled-rects-v8`, so `profile_sha256` moves.

- **Where a page's rectangles as one lattice are refused, each group of them that touch (within
  2pt) is a candidate of its own.** `-v7` read every rectangle a page painted as one lattice, so a
  footer's rule, a logo's box or a second table put a line into the grid that nothing traced across
  it, and a grid drawn whole was refused — *"column boundary 1 of 7 is not traced end to end"*. On
  ParseBench's table pages 75 the engine scored zero carried that refusal.
- **A group's grid stands only where it is the table's**: not one of three or more grids sharing
  their column lines (a table shaded in bands — two such grids can be two tables with a caption
  between), not one with a ruled row whose cells each hold three or more lines on shared baselines
  (rows the page did not rule), not one whose rows mostly run on beside it on their own baselines in
  text no other grid holds (part of a wider table), and not one with a column holding no letter or
  digit (shading drawn piece by piece around a currency sign). Ids are given only to grids that
  stand, so a page where none does keeps every id it had; where the page-wide lattice stands,
  nothing changes.
- **Measured** on ParseBench, with the benchmark's own scorer: tables 0.3667 -> 0.4092, 46 pages up
  and none down; charts 0.0942 -> 0.0977 and visual grounding 0.4680 -> 0.4687, content and
  formatting unchanged (overall 39.96 -> 40.89). opendataloader-bench unchanged on all three
  measures, no table on a document whose ground truth holds none. On the eight tree-stripped gate
  documents every table `-v7` accepted is unchanged; 60 grids it refused are read — the boxed
  assessment procedures of `nist-sp-800-53Ar5`, one per control, three of which replace a smaller
  whitespace table over the same text, and `nist-sp-800-207`'s acronym list, one table where the
  whitespace rule read two.

### A bar chart's printed labels, read as its table (decision #42)

A new profile field, `table_detection.charts`, `bar-labels-v1` (the office profiles name it
`not-run-for-this-format`), so `profile_sha256` moves. `docs/32-CHART-LABELS-SCOPE.md` is the rule.

- **On a document that declares no author structure, a bar chart that prints its numbers yields a
  table** in `tables`, under `detection_rule` `bar-labels-v1`: a header row of the series' names,
  then a row per category. A bar is a rectangle the page filled in a known colour; its value is the
  one number on it or just past its end, its category the one label at its base, its series its
  colour — named by the one label beside a legend swatch of that colour near the chart, or a
  one-colour chart's one-line title. Grouped bars (colours repeating per category) and stacked bars
  (segments of different colours end to end) give a column per series.
- **A table only where the numbers agree with the bars in order** — a bar a tenth longer never
  carries a smaller number — and a series' numbers are on six of its bars in ten or more. No label
  is read twice and no run is in two tables. **A value is never read off a bar's length**: a cell
  with nothing printed is not emitted.
- **Each cell is its label's runs**, their text concatenated; the table's cells are labels where the
  page set them, so its `locator_check` is `NotApplicable` with that reason, as a tagged table's is.
  The Markdown and HTML projections emit it where its first run falls in reading order, its runs
  inside it and nowhere else.
- **The content-stream interpreter carries the fill colour** (`g`, `rg`, `k`, `sc`, `scn`, reset by
  `cs`, saved by `q`) and records each filled rectangle with it. Operands that are not numbers, or a
  pattern, set a colour this reader does not know, and no page that parsed before stops parsing.
  Nothing else reads the colour; the ruled-table rule's rectangles are unchanged.
- **Measured** on ParseBench, with the benchmark's own scorer: charts 0.0024 -> 0.0942 (overall
  38.12 -> 39.96), content, formatting, tables and visual grounding unchanged; 330 chart cells agree
  with its ground truth, and the 5 that do not are two errors in that ground truth and three rules
  about another chart on the same page. On opendataloader-bench TEDS is unchanged, every cell is its
  runs' text, and NID 0.8834 -> 0.8819 and MHS 0.5465 -> 0.5458 fall on the three documents whose
  charts became tables, because their ground truth keeps a chart's labels as loose lines. On the
  eight tree-stripped gate documents no chart table, and every other table unchanged.
- **Measured and not taken**: a linear fit of the numbers to the bars' lengths (charts are rarely
  drawn to scale; it refused true charts), and line charts read from markers and polylines (+0.002).

### Page furniture: running heads and folios (decision #41)

A new profile field, `furniture_rule`, `margin-bands-v1` (the office profiles name it
`not-run-for-this-format`), so `profile_sha256` moves.

- **On a document that declares no author structure, a run whose line is page furniture carries
  `furniture`** — `header` or `footer`. A page's lines and tables are grouped into bands wherever
  half a body line or more separates them — the body line is the median height of the page's
  inked runs' measured boxes, counted by character — and the first band is the page's header and
  the last its footer when the band lies wholly inside the page's outer tenth, holds no table, and
  is not the page's only band.
- **Where, never what was meant**: a page title set apart at the top reads as a header too.
  Nothing is dropped; the runs stay in the text, in reading order and in every projection, and no
  projection changes.
- **The ParseBench adapter labels a furniture run's item `Page-header` or `Page-footer`**, ahead
  of any heading the type-size rule read in the same line.
- **Measured** on ParseBench, with the benchmark's own scorer: visual grounding 0.4045 -> 0.4490
  (overall 36.17 -> 37.06), content, formatting, tables and charts unchanged. On the eight
  tree-stripped gate documents it flags 5,070 lines; 5,066 repeat page to page, and the other four
  are a two-page form's running head and folio, a form's catalogue number and a cover's date.
  **Measured and not taken**: a size clause (no line taller than the body's) 0.4329 against
  0.4415 without; a cap on the band's length, 0.4305 to 0.4443 for caps of 60 to 250 characters
  against 0.4444 without; counting painted images as boxes, 0.4444 against 0.4491 without; tables
  left uncounted, 0.4480; an `/Artifact` clause, +0.0006; a margin of 8% or 12% of the page's
  height instead of 10%; and lifting furniture out of the Markdown body into the benchmark's
  page-header fields, which cost content faithfulness 0.6627 -> 0.6465.

### Superscripts and subscripts (decision #40)

- **A run carries `script`** — `superscript` or `subscript` — where it is set short (six
  characters or fewer), at most nine tenths the em of a run beside it on another baseline, and
  raised or lowered off that baseline by a tenth to half that run's em: a footnote mark, an
  ordinal's letters, a formula's index. A space between two runs of one script carries it.
  `Computed` from positions and rendered ems alone, under `page-observations-v3`; PDF only.
- **Markdown and HTML write `<sup>` and `<sub>`** around it, inside any emphasis and never
  inside a heading or a table cell; the tags are `syntax` and the text is the run's. Folded into
  `markdown-blocks-v12` and `html-blocks-v12`, which no release carries, so no rule id moves.
- **Measured:** ParseBench semantic formatting 0.3623 -> 0.4060, 219 of 317 superscript checks
  passing where none did; content faithfulness 0.6633 -> 0.6613 and opendataloader-bench NID
  0.8857 -> 0.8835, MHS 0.5478 -> 0.5465, because both score footnote marks as plain text — the
  owner took the trade (decision #40). Underline and strikeout from drawn rules were measured
  and not taken: formatting +0.0014 against an opendataloader-bench NID cost.

### A grid drawn in rules gets its cells (`ruled-rects-v7`)

**A defect, and the ruled rule's id moves:** `table_detection.ruled` `ruled-rects-v6` -> `-v7`, so
`profile_sha256` moves.

- **A grid accepted by its traced lines has one cell per face.** The ruled rule accepts a grid
  on either of two shapes of evidence — every face covered by a drawn rectangle, or every row and
  column line traced by ink — and `-v6` built cells from the rectangles alone. A grid drawn
  entirely as rules covers no face with a rectangle, so it was emitted with its rows and columns
  and **no cell at all**: its text stayed outside it, and Markdown and HTML printed an empty grid
  after the page's prose. Each face, bounded by the lines the document drew, is now a cell, and a
  run is assigned by its origin as in every ruled cell. Tracing admits no merged cell, so no face
  is a span; a grid accepted by its faces is built as before. `-v6`'s own test asserted the
  grid's shape and never a cell.
- **Measured:** ParseBench's table pages carried 51 ruled tables, 23 of them empty; none is now,
  and its table score goes 0.2375 -> 0.2801. opendataloader-bench TEDS 0.3918 -> 0.4254, NID
  0.8851 -> 0.8857; no document fell on any of its three measures. The table gate does not move:
  cell-F1 69‰, 204 cells, fabrication 0, gold negatives clean.

### Tables inferred from the whitespace across their rows (decision #38)

A fifth table rule, `whitespace-tracks-v10`, in a fifth `table_detection` field, `tracks`, so
`profile_sha256` moves on every profile (the office ones name it `not-run-for-this-format`).
[`docs/31-TABLE-TRACKS-SCOPE.md`](docs/31-TABLE-TRACKS-SCOPE.md) is the scope, set before the code,
and its §5–§12 and §14–§17 the measurements; `-v1`, three columns and three rows, and `-v2`, which
asked every table for row order, were never pushed, and `-v3` to `-v9` were pushed and are in no
release.

- **A line splits into cells wherever its ink leaves a gap wider than one rendered em**; a line of
  two or more cells opens a table whose tracks are those cells' extents, and lines below join it
  while their cells sit on the tracks by centre, left edge or right edge — as rows, sparse rows
  with empty cells, or wrapped lines of the row above. A right-aligned column of numbers is a
  column, which `unruled-align-v1` could never find.
- **A financial statement's column is one column**: a currency sign set alone joins the amount
  after it, a footnote mark raised on a row joins that row's line, and each track grows to hold
  every full row's cell — so a header centred over `$` and amount holds the next row's bare
  amount.
- **What makes it a table and not prose:** rows at a steady pitch, written row by row in the
  content stream, which tells a table from two columns of prose — waived for a grid of three rows
  and three columns or more with a column of numbers and no column of running text, a third or
  more of its cells opening lower-case, since a rate table exported cell by cell is written down
  its columns — unless the columns divide into two groups each written row by row, a table beside
  a column of text; two rows only with no empty cell, standing apart under a header-like first
  row; two columns only with four rows, and not beside a column of list labels or of rising page
  numbers; no cell reaching a neighbouring track; upright runs only, so a document number set up
  the margin is no column.
- **It runs last**, on runs no other rule's table holds, and **only where the document declares no
  author structure**: a tagged document says what is a table. A cell holds only its runs' text.
- **And inside a page's columns** (`-v4`): where the reading-order rule's first vertical cut
  divides the page and one column is prose, the rule runs again on each column alone, so a table
  in one column of a two-column page is read without the other column's lines between its rows. A
  page that is one wide table has no prose column and is not split. Any single character is a list
  label: an icon font's bullet can map to any letter.
- **Measured:** opendataloader-bench TEDS 0.1728 -> 0.3918 (15 documents rose, none fell), NID
  0.8793 -> 0.8849; no table on any of its 158 documents without one in ground truth, and none on
  the tagged gate corpus. ParseBench tables 0.0212 -> 0.2375 under `-v2`, and -> 0.3224 under
  `-v3` with `ruled-rects-v7` (0.2801 from that alone); content faithfulness and semantic formatting
  unchanged with no page moving, visual grounding 0.4034 -> 0.4042, so no inferred table took text
  out of the prose. ParseBench overall 33.37 -> 35.11; `-v4`'s pass inside a page's columns then
  tables 0.3224 -> 0.3319 (eleven pages up, none down), visual grounding 0.4042 -> 0.4045, overall
  35.94 -> 36.14, opendataloader-bench unchanged. A waiver without its last guard reads
  ParseBench tables 0.3304 and opendataloader-bench TEDS 0.4471, and drops visual grounding
  0.0003; the owner declined it (decision #39).
- **A header set on several lines above the first row is one row** (`-v5`): the lines just above
  an accepted table, each within a row and a half's pitch of the line below it, whose every cell
  sits on a track clear of its neighbours, holds fewer than thirty characters and repeats no value
  its column holds, join as the table's first row — one cell per track, its lines top to bottom —
  where they name more than half the tracks. A caption, a title over one column and a row the
  table did not take each end the band. **And a cell ends at its last inked character**: a space
  drawn wide after a value no longer carries the cell into the next column.
  ParseBench tables 0.3319 -> 0.3533, visual grounding 0.4676 -> 0.4677, content and formatting
  unchanged, overall 37.43 -> 37.86; opendataloader-bench TEDS 0.4254 -> 0.4283 and NID 0.8835 ->
  0.8834, no table on its 158 documents without one; on the tree-stripped gate documents every
  table and its first four rows are as under `-v4`.
- **A row with cells missing is a row at the table's pitch** (`-v6`): a line with a cell on the
  first track and another beside it opens a row however close it sits, unless its first cell opens
  lower-case — a label's second line continues the row above. An invoice's item with no quantity
  was folded into the item above (`2 3 | Widget B Widget C`), and so were a control matrix's rows
  that leave columns blank. **And a first column of nothing but bullets is a list at any width**:
  a list's items beside the lines of another flow set level with them, which the split rows would
  otherwise have let through. ParseBench tables 0.3533 -> 0.3667 (75 pages up, 15 down), visual
  grounding 0.4677 -> 0.4680, content and formatting unchanged, charts 0.0031 -> 0.0024 — one chart
  page's table, whose region labels wrap onto a second line beside its 2022 rows, is no longer read
  — overall 37.86 -> 38.12; opendataloader-bench unchanged, no table on its 158 documents without
  one; on the tree-stripped gate documents rows a table had folded together stand apart, and no
  table is added.
- **A header set off its columns is still theirs** (`-v7`, decision #49): a header line of two
  cells or more whose cells do not each sit on a track — a column name centred over figures set
  flush right — gives each cell the track whose centre is nearest its own, where they come out
  strictly left to right; and the band's first line may stand two rows' pitch above the table,
  where a rule and its padding set a header off its first row. A header the table cannot be built
  with is none, and the rows stand as without it. ParseBench tables 0.4833 -> 0.4932 (48 pages up,
  5 down, four of them stacked headers now split in two), charts 0.1019 -> 0.1035, content and
  formatting unchanged, overall 44.01 -> 44.24; opendataloader-bench TEDS 0.4949 -> 0.5060, 5
  documents up and none down; the tree-stripped gate documents' tables unchanged. **The owner
  accepted a breach of the scope's bound 3**: visual grounding 0.5174 -> 0.5173, where a caption
  (`Table II:`) and a key figure set over a table (`2023: 85%`) were taken into headers on two
  pages, and one opendataloader-bench document's NID 0.8632 -> 0.8283, where a header set on three
  lines was taken in part.
- **Two numbers set closer than an em are two cells** (`-v8`, decision #51): a line the table would
  end at, a cell of which holds two numbers, joins with them split at the widest gap between its
  runs where that makes it a row — a financial statement's two years' amounts a space apart in
  narrow columns. Two words are not split. ParseBench tables 0.4932 -> 0.4954, 10 pages up and
  none down; every other dimension unchanged on every page; overall 44.42 -> 44.46;
  opendataloader-bench TEDS 0.5060 -> 0.5114 and NID 0.8839 -> 0.8843, none down; the tree-stripped
  gate documents' tables unchanged.
- **A line wider than the table re-tracks it, and a row made tall reaches past the pitch** (`-v9`,
  decision #52): a line with more cells than the table has tracks, at the row pitch under three rows
  or more each holding a digit, gives the table its cells as tracks where every row sits on them —
  a table that opened on a row leaving a column empty ran on past its first full row; and a full row
  more than three and a half pitches below the row above joins where it sits within them of that
  row's last wrapped line, on a table of three tracks or more, at the row's size, the row wrapped on
  some tracks and not all — and a table that reach cannot keep stands without it. ParseBench tables
  0.4954 -> 0.5010, 17 pages up and 2 down; visual grounding 0.5252 -> 0.5253; every other dimension
  unchanged on every page; overall 44.46 -> 44.57; opendataloader-bench TEDS 0.5114 -> 0.5122, no
  table on a document without one; the tree-stripped gate documents' tables unchanged.
- **A cell of several numbers is as many cells** (`-v10`, decision #53): failing `-v8`'s pair, a
  cell cut at every gap between its runs wider than a word space joins as that many cells, each a
  number on a track of its own, left to right. ParseBench tables 0.5010 -> 0.5026, 2 pages up and
  none down; every other dimension and opendataloader-bench unchanged; overall 44.57 -> 44.61.
- **Dot leaders end a cell, a table takes the rows of data above it, and a stub heading may run
  long** (`-v11`, decision #55): a run ending in three dots or more ends its cell unless the next run
  is leaders alone; a currency sign set alone joins the figure after it in a cell of several
  numbers; once a table stands, each line above it within a row and a half's pitch that fits its
  tracks, names itself on the first track and holds a number in half its cells or more joins at
  the top before the header band climbs; a header line of two cells or more may hold a long stub
  heading on its first track; and titles drawn with dot leaders, each holding a letter, over a last
  column of numbers are a table of contents at any width. ParseBench tables 0.5026 -> 0.5066, 22
  pages up and none down; visual grounding 0.5253 -> 0.5258; every other dimension unchanged;
  overall 44.67 -> 44.76. On the gate documents three tables of contents `-v10` read as tables are
  none now; the other 539 tables are unchanged.
- **A label column written as one block before its values is the table's** (`-v12`, decision
  #56): the guard that refuses a grid whose columns divide into two groups each written row by row
  — a table beside a column of text — stands aside where the two groups are the first column and
  the rest, and the first column holds a cell in every row, each shorter than a line of prose. A
  spreadsheet's export writes its labels so. ParseBench tables 0.5066 -> 0.5128, 7 pages up and
  none down; every other dimension unchanged; overall 44.76 -> 44.89. opendataloader-bench TEDS
  0.5122 -> 0.5339, one document's table back; the gate documents' tables unchanged.
- **A bar chart is read from bars drawn with their corners twice, from groups read off their
  gaps, from bars coloured one per category, and named by a legend set beyond its categories**
  (`bar-labels-v2`, decision #57): a filled path whose corners repeat is a bar, in a list only the
  chart rule reads; where no period of colours holds, a gap more than twice the widest narrow one
  ends a group and each bar's colour names its series; three bars or more, each its own colour,
  are one series and take no title; and a legend's distance is measured from the chart and the
  labels it read. ParseBench charts 0.1035 -> 0.1179, 13 pages up and none down; every other
  dimension unchanged; overall 44.89 -> 45.17. opendataloader-bench's reading order moves on two
  documents whose charts became correct tables (NID 0.8846 -> 0.8841), the trade decision #42 took.
- **A header's last line, read as the table's first row, is the header's** (`-v13`, decision #58):
  a header set on two lines whose lower line has a cell on every column opened the table itself,
  and the band above took only the upper line. Where the band names more than half the tracks on
  its own, a first row whose cells on the columns of numbers hold no digit, run shorter than a line
  of prose and repeat no value of their columns joins the header row; a row of placeholders (one
  word in three cells or more) stays a row. ParseBench tables 0.5128 -> 0.5280, 31 pages up and one
  down; every other dimension unchanged; overall 45.17 -> 45.48. opendataloader-bench and the gate
  documents' tables unchanged.
- **A glyph name is read by the Adobe Glyph List** (decision #59, `cmap_data_version`
  `annex-d-encodings-4`): the list, table version 2.0, is vendored unmodified under Adobe's
  BSD-3-Clause licence (`vendor/agl/`, `NOTICE`); a `/Differences`, `MacRomanEncoding` or
  font-program glyph name the profile's own table does not hold is read as the list gives it, never
  as a private-use value. Runs omitted for an unmapped code on ParseBench: 10,895 on 143 documents
  -> 10,019 on 73. Content faithfulness 0.6657 -> 0.6669, visual grounding 0.5258 -> 0.5266 (one
  page down: its restored quotation marks close a gap the block rule read as a paragraph break),
  charts 0.1179 -> 0.1184; overall 45.48 -> 45.53.
- **Two flows of numbers side by side are read as two tables** (`whitespace-tracks-v14`, decision
  #60): two tables set side by side — a schedule's two panels, a two-column page's tables level
  with each other — written one panel and then the other were refused as two flows, the shape of a
  table beside a column of text. Where each flow holds a column of numbers none of which ends in dot
  leaders, and no column is running text, each is now read on its own, from the last table's end
  down. ParseBench tables 0.5280 -> 0.5312, 6 pages up and none down; visual grounding 0.5266 ->
  0.5268; every other dimension unchanged on every page; overall 45.53 -> 45.60.
  opendataloader-bench and the gate documents' tables unchanged.
- **A run's advance is its travel along the declared x** (decision #61, `docs/22-WORD-BOXES-SCOPE.md`
  §9 item 2's open half): `PdfLocator::advance` was measured along the text matrix's x before any
  rotation, so text a producer turns upright with its text matrix on a `/Rotate 90` page advanced
  0, and the Markdown and HTML projections set every run of its lines as a block of its own. It is
  now the pen's travel in the declared system wherever that runs forward along the x axis, as the
  run's box already was; upright text on an unturned page is unchanged bit for bit. ParseBench
  content faithfulness 0.6669 -> 0.6696, semantic formatting 0.4365 -> 0.4402, no page down on any
  dimension; overall 45.60 -> 45.73. opendataloader-bench, the gate documents' tables and the
  heading bounds unchanged.
- **A script is part of the line it is set in** (`line-units-v4`, decision #63): a subscript, a
  superscript or a footnote mark sits on a baseline of its own — the `k` of `Qₖ`, the `2` of `CO₂`
  — and was a line, and a layout unit, of its own, so the line around it went on as several units.
  A line set under seventeen twentieths of the line before it in reading order, its baseline within
  half that line's height, inside that line's extent past its start, is now that line's.
  `layout_unit_rule` moves `line-units-v3` -> `line-units-v4`, so `profile_sha256` moves.
  ParseBench visual grounding 0.5268 -> 0.5316, 40 pages up and 10 down (the owner took the
  trade); content one page down by 0.00003; formatting, tables and charts unchanged on every page;
  overall 45.73 -> 45.82. opendataloader-bench, the gate documents' tables and the heading bounds
  unchanged.
- **A page states the box a viewer shows** (decision #62): each page record gains `visible`, the
  page's `/CropBox` clipped to its media box in the declared system, written only where it is
  narrower than the page; every coordinate stays in the media box's frame, which `width` and
  `height` describe, and the seal refuses a visible box past its page. A consumer that draws the
  page shows that box alone; the ParseBench adapter now places its items on it, as the benchmark's
  picture of the page holds them. Additive, folded into the unreleased schema `0.8.0`. ParseBench
  visual grounding 0.5316 -> 0.5367, the 7 pages that crop up and none down (`Preview` 0.03 ->
  0.70); every other dimension unchanged; overall 45.82 -> 45.92.
- **The ParseBench adapter reports a table once**: a `ground` element whose runs a reported table
  holds is no longer an item of its own as well. The headline grounding score does not move.

### Headings get levels, and a bold line that stands apart is one (decision #38)

`heading_inference_rule` `type-size-v2` -> `-v4` (`-v3`, without the numbered clause, was never
pushed), so `profile_sha256` moves. Every line `-v2` read as a heading `-v4` reads as one.

- **Levels.** Inferred headings are ranked by the size they are set in, largest first, and within one
  size by the depth of their own section number (`2` above `2.1`), into levels 1 to 6.
  `text_run.inferred_heading_level` carries a level past 1 and is absent at 1; Markdown writes `##`
  to `######` and HTML `<h2>` to `<h6>` (`markdown-blocks-v12`, `html-blocks-v12`). A build that
  denies unknown keys — 0.63.0 and earlier — refuses this build's extract of a document with one.
- **A bold line that stands apart is a heading**: every run bold, at the body em or larger, 2 to 80
  characters mostly letters, not starting lower-case or ending with a full stop, in a document whose
  body is not bold, where the leading-gap cut gave the line a block of its own. It is the level below
  the smallest heading size. This is the font-weight clause refused on 2026-09-20, with what that
  measurement said it lacked; decision #38 amends decision #29's rider for its one bit of position.
- **A numbered bold line needs only room above it** (`-v4`): one opening with a section number
  (`3.1.`, `IV.`) stands apart where more than half its height of space stands above it, since a
  numbered heading is often set tight over its text. Judging every bold line by the spacing was
  measured and refused: 203 false headings on `nist-sp-800-171r3`.
- **`headings-inferred-from-type` states both counts**, by size and by weight.
- **Measured** on the eleven documents whose authors declare headings, tree stripped: right headings
  106 -> 464, false 147 -> 258; the rate bound holds (0.00%..4.61%, worst `cfpb-home-loan-toolkit`,
  unchanged) and the count bound fails only where it failed before, `nist-sp-800-218`'s title, 10
  against 7. opendataloader-bench MHS 0.3779 -> 0.5398; two documents fell (`01030000000121`, a bold
  label read as a heading; `01030000000037`, a figure caption read by size beside a right heading),
  which breaches §7.5's bar 2 on each; the owner accepted both (decision #39).
  ParseBench overall unchanged: content faithfulness 0.6627 -> 0.6623 on six pages where a numbered
  title now projects as `##`, visual grounding 0.4030 -> 0.4034.

### Bold and italic, where the font declares them (decision #38)

- **A run carries `bold` and `italic`** (`text_run.bold`, `text_run.italic`, absent where false)
  where the font that drew it declares the style: a `/FontWeight` of 600 or more or the ForceBold
  flag, the Italic flag, or a style word in its `/BaseFont` (`Bold`, `Black`, `Heavy`, `Semibold`,
  `Demibold`; `Italic`, `Oblique`). Read under `page-observations-v3`. A build that denies unknown
  keys — 0.63.0 and earlier — refuses this build's extract of a document with a bold or italic run.
- **Markdown writes `**bold**`, `*italic*` and `***both***`, HTML `<strong>` and `<em>`**, one
  span over the runs that share a style, never inside a heading or a table cell and never across a
  block (`markdown-blocks-v12`, `html-blocks-v12`). The markers are `syntax` in the anchor map.
- **Measured:** ParseBench semantic formatting 0.0970 -> 0.3487 (bold checks 3.5% -> 36.6%,
  italic 0.7% -> 30.1%), content faithfulness unchanged. opendataloader-bench NID 0.8847 -> 0.8793,
  because its scorer counts the markers as text and its ground truth marks bold once in 200 files.

### Form XObjects are read as page content (decision #37)

`observation_rule` `page-observations-v2` -> `-v3`, so an artifact from this build is not comparable
with one from before it. [`docs/30-FORM-XOBJECTS-SCOPE.md`](docs/30-FORM-XOBJECTS-SCOPE.md) is the
scope, and its §13 the measurements.

- **A `Do` naming a `/Form` runs the form's content stream where it stands**, under its `/Matrix`,
  with its own `/Resources` (the page's where it has none), each time it is drawn, nested to a depth
  of eight and never into itself. Its text runs and images are the page's. Through 0.63.0 a form was
  counted and not read, and a page whose whole content was one form emitted no text.
- **Everything the page's own operators read is restored after a form**, so the page's own runs are
  what they were: over 2,308 documents no run was lost and no document newly refused, while 566
  gained 82,285 runs. ParseBench content faithfulness 0.6478 -> 0.6612.
- **A run drawn inside a form names its font by the resource path that reaches it**: `font_id`
  `Xf1/F1` is font `/F1` of the form the page names `/Xf1`.
- **`form-xobjects-not-descended` now counts only the forms not entered** — one drawing itself,
  one nested past eight, one whose `/Matrix` is not six numbers — and `form-xobject-text-not-descended`
  says what descent does not reach. **New:** `form-xobject-mcids-not-bound` counts the `/MCID`s
  forms open, which index a `/StructParents` this reader does not open and bind nothing.
- **A form's rectangles and lines are not offered to the table rules.** Offered, a header tab drawn
  by a form broke two tables on opendataloader-bench (TEDS 0.1728 -> 0.1343) and ParseBench's table
  score did not move; withheld, both corpora score as before.
- **`classify` counts the text a page draws through a form**, so a page whose whole content is one
  form is no longer `no-text`, and a form's images count toward `image_count`.
- **`tag` refuses a document showing text through a form**: the writer wraps the page's own text
  operators and does not rewrite a form's stream. It tagged six such documents of 271 before,
  covering their page text only.
- **Not met:** the scope's bar that opendataloader-bench NID not fall. It moved 0.8849 -> 0.8847, the
  net of 24 documents rising and one falling 0.31, where a chart's labels drawn by a form stop the
  gutter cut dividing two columns.

---

## [0.63.0] — what reading may cost is bounded, and PDFDocEncoding read where three decoders agree

**A MINOR, because readers, both projections, the MCP server and the profile changed.** Most of
this version answers what review 2026-09-26 left open at 0.62.0, and the two cost findings of
2026-09-25: reading a PDF or a spreadsheet has a ceiling it refuses past, by name; MCP answers each
request in a process of its own; and shapes the readers used to read otherwise than a renderer — an
object that did not decrypt, an operator given too many operands — are refused. One reading is new:
a PDF text string in PDFDocEncoding is read through a table derived from three independent
decoders, where it used to be read only where it matches Latin-1. And the profile names two more
things output depends on.

**Measured on real documents, little of it moves output.** Against the v0.62.0 release binary over
332 local documents — this repository's fixtures and Ethos's, the gate-zero corpus and
opendataloader-bench's 200 — with identity blanked and the six moved rule ids mapped, `markdown`
and `html` are byte-identical on all 332 and `classify` on all 316 PDFs, and no exit code changes.
Of the 332 extracts, 171 are identical. Each of the other 161 differs only where this entry says:
145 PDFs carry the reworded declaration below, and for 135 of them it is the only difference; the 16
office documents differ only in their backend string, which carries the version; seven NIST
documents gain 71 outline titles; three documents gain `string-ends-mid-code`; and one
opendataloader-bench document's nine link texts read an en dash where they read U+0085. The
refusals below are of malformed, crafted and hostile inputs. The numbers given with each change are
quoted from the commit that made it, measured against that commit's parent.

### What reading may cost is bounded

- **A PDF** (decision #34). Nothing bounded what a content stream decodes to or how many operations
  a page holds, and pages read in parallel multiplied both by the host's cores: 17 KB reached
  2.6 GB on one page, and forty pages sharing one stream took 8 GB, exit 0. Each is now held to a
  ceiling set far above a census of 1,294 real PDFs and refused past it as `resource_limit`, naming
  it: 64 MiB decoded per stream and per page's content; 1,048,576 operations per page, counted
  before each is kept; and per document, 33,554,432 operations and 1 GiB of content. A page past
  65,536 operations is read after the others, alone, in page order, and output does not depend on
  which pass read it. The 17 KB file is refused at 118 MiB. The forty-page one still reaches
  3.3 GiB before it is refused: each dense page read in turn leaves resident memory about 85 MiB
  higher, and the document's ceiling bounds that at about 32 pages, where it was unbounded.
- **A spreadsheet.** A part's inflated size was bounded and its cells were not: an XLSX cell citing
  a shared string clones it, and an ODS repeat copies its cell. An 8,017-byte workbook citing one
  1 MiB string from 1,024 cells made a 1.07 GB artifact. One budget per document now holds every
  sheet's cells to 1,000,000 cells, 64 MiB of text and 64 MiB of locator strings, each refused past
  as `resource_limit`; that workbook is refused at 69 MiB. Two sheets naming one part are refused
  before either is read.
- **An MCP session.** One process served every call, and the allocator kept what each call freed:
  sixteen `locate` calls took one server from 448 MiB to 4,480 MiB with no plateau. Each request
  line now runs in a process of its own, which returns its memory when it ends: the same sixteen
  peak at 737 MiB, and the server holds 2.4 MiB after the last reply. Replies are byte-identical.
  The cost is a process start, about 7.3 ms a line on macOS, inside the noise of any call that does
  work. A line whose process fails is answered with JSON-RPC's internal error under its own id, and
  the session goes on. The verified-digest memo is carried between one session's processes over a
  pipe the host cannot write, keyed by the binary's version, and decision #24 is amended to say so.
- **`tag`** splices and deflates each page as it plans it and keeps no page's bytes after: a
  200-page file sharing one 400 KB stream went from 3.0 GB to 1.0 GB resident. No output byte moved
  over 803 PDFs.

### Refused, by name

- **An encrypted object `lopdf` could not decrypt.** `lopdf` discards the error and keeps the
  ciphertext, so an annotation whose `/Contents` was a byte short extracted ciphertext as its text,
  exit 0. Each object is now decrypted again through `lopdf`'s own call, which reports a failure,
  and one that fails refuses the document as `malformed`, naming it. One failure is `lopdf`'s own: a
  signature's `/Contents` is stored unencrypted, so a `/Type /Sig` dictionary carrying `/ByteRange`
  keeps that value as written, as qpdf 12.3.2 does; encrypted copies of three signed IRS forms,
  which `lopdf` fails on in every AES variant, read byte-identically. Of 1,260 encrypted PDFs,
  under `extract` and `classify`, only the review's two crafted files change.
- **An operator given more operands than PDF 32000-1 Table A.1 gives it.** The interpreter read
  operands from the front and a renderer pops them from the back, so a `Tm` given more than six
  numbers placed text where neither Ghostscript nor CoreGraphics draws it.
- **A structure element whose `/S` or `/ID` is not UTF-8.** Decoded lossily, `/ID <FF>` and
  `/ID <FE>` gave two elements one `element_id`, `U+FFFD`. No corpus element needs another reading:
  0 of 178,239.
- **In `classify`, what `extract` refuses.** A page whose content `extract` refuses was classified
  `no-text`, exit 1, and an operator Table A.1 does not list was counted, exit 0. Each now exits 2
  with `extract`'s own message, naming the page. Over 2,088 PDFs, 8 moved: a corpus document
  whose `/Filter` is not a name, and seven of the review's hostile files.
- **A DOCX, XLSX or PPTX package naming one entry twice.** They read the first, where Python's
  `zipfile` and `textutil` read the last; the ODF and EPUB readers already refused it, and all seven
  package readers now share one check.
- **An artifact of a type or version its reader does not read.** Only the representation checked
  its identity: the Markdown, HTML, locations, extract, classification and grounding-validation
  readers read `9.9.9` or `not.an.artifact.v7` as their own shape, and the SDKs' `nodeGet` and
  `node_get` checked a type prefix only. Each now refuses, naming what it reads. Two read wider on
  purpose: extract also reads `0.4.0`, the shape before outlines, and `ethos.grounding.v1` still
  parses any identity, because `grounding-check` answers it as Ethos does, `unsupported_version`.
- **An MCP argument a tool's schema does not declare.** Every tool advertises
  `additionalProperties: false`, yet `extract` given `"max_pages": 1` read all six pages of a
  six-page document, so a host that believed it had bounded the call had not. It is
  `INVALID_PARAMS` now, naming the key.

### Characters read

- **PDFDocEncoding, where three decoders agree.** A PDF text string that is not UTF-16BE is
  PDFDocEncoding, and this engine read it only where it matches Latin-1: 69 outline titles in the
  fixtures were absent and counted, and `0x85` read as the C1 control U+0085 where the document
  means an en dash. `vendor/generate-pdfdoc-encoding.py` reads a 256-entry probe back through qpdf
  12.3.2, pdf.js 5.7.284 and Ghostscript 10.06.0 and emits a code only where all three give the
  same scalar: 252 of 256. The four they part over — `0x1B`, `0x7F`, `0x9F`, `0xAD` — stay refused
  by the strict decoders and become U+FFFD in the lenient one. Over 332 local documents 71 titles
  gain their text and none lose it, and opendataloader-bench `01030000000172`'s nine links read
  `Mann– Whitney`.
- **A form field's value and an annotation's text** are decoded strictly, as a title is: UTF-8
  behind its byte-order mark reads as UTF-8, not mojibake, and a value that will not decode leaves
  the field's value `unsupported` or the annotation's text empty, keeps the node, and is counted
  under a new limitation, `form-annotation-text-undecodable`, which none of the 332 documents above
  carries. Tab, line feed and carriage return are admitted. Labels (`/T`, `/NM`) keep the lenient
  decoder.
- **`/Resources` inherited from `/Pages`** is read by the fonts, the images and `classify`, as the
  writer already read it; a document whose font sat on `/Pages` was refused. No corpus document
  inherits its resources.
- **U+0000 is not written into Markdown or HTML**, and is counted in a new census bucket,
  `null-characters-not-projected-v1`. Neither format carries it — CommonMark replaces it with
  U+FFFD and an HTML parser drops it — so a segment holding one rendered as a string its node does
  not hold. Every other control survives both formats and is written as before. No corpus document
  holds one.

### Declared

- **`string-ends-mid-code`**, a new limitation. A string of odd length under a two-byte codespace
  ends in a lone byte, which this engine reads as a code of its own, as Ghostscript renders it;
  pdf.js and §9.7.6.3 read it otherwise, so no reading is the document's own. Dropping such runs
  removed 27 that renderers draw, so the reading is kept and declared, with the count of runs.
  Of the 332 documents above, three carry it: 3,919 runs in gate-zero's `nist-sp-800-53r5`, 937
  in `nist-sp-800-53Ar5` and 77 in opendataloader-bench `01030000000120`.
- **No declaration calls a text box glyph ink.** Contract §5.3 settles that a run's box is the pen's
  advance over the font's envelope, yet the details of `non-text-nodes-not-projected` and
  `geometry-absent-not-groundable` still said a grounding bbox means measured ink. Both are
  reworded; of the 316 PDFs above, 145 carry the first and 34 the second. MCP's `extract` tool,
  both SDKs and their LangChain tools now describe a reader of nine formats rather than of a PDF.
- **The writers declare** that a line end written raw inside a literal string is written back as
  `\r`, which qpdf reads as CR LF where the source meant LF (`docs/23-AUTO-TAGGING-SCOPE.md` §9 item
  8). No corpus string carries one.

### The draft schemas describe what the engine emits

Four drafts rejected every artifact the engine emitted — jsonschema failed 290 of 290
representations — while the five schema guards passed, because they pin constants and nothing
compared an artifact with its schema. The drafts now follow the Rust types, and `draft_schemas.rs`
walks every artifact the engine emits for each engine and office fixture against its draft. Over
1,723 artifacts from 296 documents jsonschema fails none. The extract and classification drafts no
longer state a schema version, which had gone stale.

### Identity

**The profile names two more things output depends on** (decision #35):

- `unicode_data_version`, `std-unicode-16.0.0` on the pinned toolchain. Markdown and HTML read
  `char::is_alphabetic` and `char::is_whitespace`, whose tables follow the compiler: between rustc
  1.88 and 1.98, `is_alphabetic` changes for 4,662 scalars. A toolchain with other tables now moves
  `profile_sha256` instead of moving the projections silently.
- `backend.components`, the resolved version of each third-party crate beside the backend that
  decides output: `flate2` 1.1.9, `read-fonts` 0.36.0 and `skrifa` 0.39.0 on the PDF profile, and
  `flate2` and `quick-xml` 0.41.0 on the seven package profiles; none on RTF. A test holds all
  seventeen to `Cargo.lock`, and a CI job, `dependency-bytes`, compares a Dependabot pull request's
  artifacts with its base's, identity blanked (`ci/artifact-bytes.py --identity-blind`). The skrifa
  0.47 bump waits on it.

A test now requires every profile field to reach the bytes the profile is hashed from: the review
added a `#[serde(skip)]` knob that moved representation fingerprints with `profile_sha256`
unchanged, and every guard passed.

**Between releases `main` carried `0.63.0-dev.1`** (decision #33). This release drops `-dev.1`,
and the next opens as `0.64.0-dev.1` right after the tag.

**Six rule ids move here**, each owed by a change made since 0.62.0 and deferred to the release:
`page-observations-v2` (inherited resources), `form-annotations-v2` (strict decoding and the
PDFDocEncoding table), `outlines-v3` and `cmap_data_version` `annex-d-encodings-2` (the table), and
`markdown-blocks-v11` with `html-blocks-v11` (U+0000). No office rule id moves: the office changes
are refusals. Each id's documentation says what moved under it. `profile_sha256` is
`sha256:8b9d5f04…`.

**No schema version moves.** `REPRESENTATION_SCHEMA_VERSION` stays 0.7.0 and
`EXTRACT_SCHEMA_VERSION` 0.5.0, and the Markdown and HTML versions stay where they were. The
profile gains two keys, and an artifact carries only its hash. The two new limitation codes,
`string-ends-mid-code` and `form-annotation-text-undecodable`, and the new census bucket are values
inside existing keys.

Decision #35 records the owner's calls before this release. Its unruled table candidates per
`region` were measured before they were built and recovered none of the eleven pages they were
for, so they are deferred and those pages stay refused and declared
([`tables-why-zero.md`](docs/measurements/opendataloader-bench/tables-why-zero.md)).

---

## [0.62.0] — two adversarial reviews answered, and a page the cut cannot divide read top to bottom

**A MINOR, because readers, writers and the reading order changed.** 0.61.0 was reviewed
adversarially twice, on 2026-09-25 (47 findings) and 2026-09-26 (80 more), and most of this version
is the answer. The PDF reader refuses, by name, what `lopdf` would have it read otherwise than a
renderer draws it, or read in part. The office readers read characters their files state and used
to drop or weld together. Both writers refuse a rewrite that would break what they copy. Four things
that were silent are declared. One ordering change rides with them: `gutter-columns-v4` reads a page
the vertical cut does not divide down its leading-gap slabs.

**On real documents most of it moves nothing.** The reader's refusals are of malformed and crafted
inputs: on the corpus, `extract`, `classify` and `tag` keep every exit code, and `overlay` refuses
only the three signed IRS forms whose signature it used to invalidate. Against 0.61.0 over
a private corpus's 981 documents, **4 are newly refused** — each draws with a composite font whose
`/Encoding` is an embedded CMap and which has no `/ToUnicode`, so this profile has no source for its
text — and **1 that 0.61.0 refused now reads**, a document listing a `/GBK-EUC-H` font none of its
text uses. What moves on the 426-input corpus: `gutter-columns-v4`'s order on 67 documents, three
new declarations, one RTF fixture whose declared Windows-1252 bytes now read, two reworded
sentences every PDF artifact carries, those three `overlay` refusals, and the identity every
version moves.

### What `lopdf` reads otherwise is refused, by name

`lopdf` 0.44 is lenient where a renderer is not, and where it is lenient this reader emitted a
`complete` artifact of what `lopdf` happened to hold. Each shape below now refuses, naming the page,
the stream or the object:

- **An object the cross-reference table lists in use and `lopdf` did not load** — dropped for one
  stray `)`, or a stream whose `/Length` resolves nowhere — refuses at open. A lost `/ToUnicode`
  extracted `ABC` through the base encoding where Ghostscript draws `ZYX`. 0 false refusals on the
  review's 1,316 corpus pairs. An undefined `/Contents` reference and an explicit `null` still read
  as the nothing §7.3.10 makes them.
- **An object a later revision deleted.** `lopdf` records no free entry, so an older section's
  in-use entry resurrected it: a deleted annotation extracted as evidence, and `tag` drew it again.
  The cost is stated: a legitimate update that replaces an object and frees the old one is refused
  too.
- **A content stream whose filter does not decode**, a `/ToUnicode` likewise, and a `FlateDecode`
  anywhere in a chain whose deflate data stops early. `lopdf` hands back the raw or partial bytes as
  a success. `/Filter []` names no filter, so it reads the stream's own bytes, where it used to read
  nothing.
- **A page tree that is not a tree** — a kid named twice, a node naming itself, a kid of no type.
  One self-naming node gave 3, 8 and 53 pages as unrelated objects were added. A legal 300-level
  chain reads, as `get_pages` reads it.
- **A page read otherwise than a renderer reads it**: a string cut by the end of a `/Contents`
  stream, and a filtered inline image whose data holds a false `EI` window. The first extracted
  `Amount due` where Ghostscript draws nothing; the second, `HIDDEN FROM VIEWERS`, which `tag` then
  drew.
- **Work that grew without a bound.** A structure tree referencing one subtree from many places ran
  past 60 s at 2,953 bytes; 100 `bfrange` rows reached 461 MiB; 32 fonts naming one CMap parsed it
  32 times, 2,456 MB, and now parse it once, 81 MB, under one ceiling per document; a 454-byte file
  whose xref `/W` asks for 64 TiB aborted every command and ended an MCP session. Each is bounded
  now, and past its bound refuses as `resource_limit`.
- **An encrypted document whose object streams nest**, which `lopdf` resolved in `HashMap` order:
  20 runs of one binary gave two different artifacts.

Two more are not refusals: a NaN path coordinate no longer panics, and an image `lopdf` loaded
without its stream — a `/Length` that misses the data — is counted as an unresolved `Do`, where it
was declared a form not descended on a page that draws no form.

**A font this profile cannot decode refuses where text is drawn with it**, not where a page lists
it — the one corpus document above.

### Characters the file states, read

- **RTF.** A backslash before a line break is `\par`, which is how Cocoa ends every paragraph: every
  TextEdit or `textutil` file came out as one paragraph, and now reads as its own. A byte a stream
  declares Windows-1252 (`\ansicpg1252`, in an ANSI-charset font) is that character, so `Café naïve
  Müller — €5` no longer reads `Caf nave Mller  5`; any other byte above 0x7F is counted as before.
  A line break is no longer one of the fallback characters a `\ucN` skips.
- **DOCX.** A run's `<w:tab/>`, `<w:br/>`, `<w:cr/>` and `<w:noBreakHyphen/>` are the characters
  they state (`Line oneLine two` read one word across the break). A CDATA section in `<w:t>` is
  read. A tracked move's text is read once, where `<w:moveTo>` puts it; its old place in
  `<w:moveFrom>` is counted. A self-closing `<mc:Choice/>` is taken as a long one is, and a
  self-closing `<w:p/>` or `<w:r/>` is counted, so an address no longer depends on how the file was
  serialized.
- **XLSX.** `_xHHHH_` escapes are the characters they name, decoded once.
- **Every XML reader** normalises line ends as XML 1.0 §2.11 requires; a `<w:t>` holding CRLF read
  `a\r\nb`.
- **PDF.** A CMap's `%` comment is not a mapping, an uncarried `/BaseEncoding` is refused as the
  same name under `/Encoding` is, `/1` is not a glyph name for `1`, and a composite font with an
  embedded CMap and no `/ToUnicode` is refused rather than read a byte at a time. An outline title
  is decoded by the strict rule throughout: `0xA0`, `0xAD`, half a UTF-16 unit, a language escape
  and a UTF-16LE byte-order mark leave it absent and counted; UTF-8 behind its mark reads as UTF-8;
  an indirect `/Title` is read.

### Four silences, now declared

- **`form-xobjects-not-descended` is on the page that drew the form**, the first page-scoped
  limitation this engine emits, and `page_binding_status` answers `CapabilityLimited` for that page:
  a search that finds nothing there has not observed that the page says nothing. 49 corpus documents
  gain 52 such entries.
- **`replacement-character-in-text`** counts runs holding a `U+FFFD` the document's own font maps a
  code to — read as written, and counted because nothing else tells it from a substitution this
  engine never makes. 11 corpus documents, 275 runs.
- **`actual-text-not-read`** counts marked-content sequences and structure elements carrying
  `/ActualText`, `/Alt` or `/E`: 57 corpus documents, 378 sequences and 465 elements. Reading
  `/ActualText` would replace drawn text and is its own decision; declaring it is not.
- **`right-to-left-not-reordered`** also covers the astral right-to-left ranges, so Adlam or
  Imperial Aramaic no longer declares nothing.

### The writers refuse what a rewrite would break

`tag` and `overlay` re-serialise the whole document, and on each shape below at least one of them
wrote a broken copy and exited 0. Both now refuse before any work: a document the empty user
password opened (written back in the clear, its permissions gone); a signed one (`overlay`
invalidated the usage-rights signature on three IRS forms); a real `lopdf` read as infinite or would
print as an integer past 2^63 (qpdf refused, or read the object as null); object numbers far past
the object count (one object numbered 10^9 kept `overlay` busy 2.2 s); and a stream `lopdf` read as
its bare dictionary, whose image Ghostscript draws in the source and not in the copy. `tag`'s
planner is no longer quadratic in a page's blocks: 32,000 blocks, 6.63 s to 1.02 s, byte-identical.

### A page the cut cannot divide is read top to bottom

`gutter-columns-v4` (decision #32). Where the first vertical cut finds no gutter, the page is read
down its leading-gap slabs, content-stream order kept inside each. On opendataloader-bench NID moves
0.8714 → 0.8810; 49 documents rise and 4 fall, three of the four being pages set in columns the cut
cannot divide. Over the 426-input corpus 67 documents change run order on 196 pages, and 3,906 of
those pages' 219,393 runs move. No text, locator, box, table cell or inferred heading changes; node
ids, ordinals and block numbers follow the order.

### The CLI and the library

A failed write to stdout exits 2, not 0, and a closed stderr no longer aborts the process. `verify`
no longer runs a binary found relative to the working directory — whoever controlled a parent
directory chose the program. `extract --max-pages` is refused for office bytes, which have no page
budget, instead of being ignored. The library refuses to extract under a profile whose `xref_repair`
is not the one the document was opened under, and to seal a representation under a profile other
than the extract's.

### Faster, and no byte moves

Canonical serialization writes members in place and permutes them only when keys arrive unsorted,
strings are copied a run at a time, and `extract` streams its envelope instead of assembling it:
nist-sp-800-53Ar5 12.89 → 5.61 s and 3,824.6 → 3,059.9 MiB peak, nist-sp-800-161r1 3.65 → 1.59 s.
2,872 of 2,872 comparisons identical.

### Identity

**Between releases `main` carried `0.62.0-dev.1`** (decision #33): review N02 found public `main`
signing different DOCX bytes under the released 0.61.0 identity. This release drops `-dev.1`, and
the next opens as `0.63.0-dev.1` right after the tag.

**Eight rule ids move here**, each owed by a reader change made since 0.61.0 and deferred to the
release:
`declared-font-codes-v2`, `outlines-v2`, `docx-document-order-v2`, `docx-wt-verbatim-v3`,
`xlsx-stored-value-verbatim-v3`, `pptx-at-verbatim-v3`, `rtf-stated-characters-v2` and
`epub-xhtml-blocks-verbatim-v2`. Each id's documentation says what moved under it.
`gutter-columns-v4` moved in its own commit. `profile_sha256` is `sha256:6644906f…`.

**No schema version moves**: no key is added to or removed from any artifact, so
`REPRESENTATION_SCHEMA_VERSION` stays 0.7.0 and `EXTRACT_SCHEMA_VERSION` 0.5.0. The two new codes
are values inside an existing key.

---

## [0.61.0] — the outline an author wrote down, and an ODF heading at the level it declared

**A MINOR, because readers changed.** A PDF catalog's `/Outlines` is read for the first time,
and an ODF `<text:h>` projects at the level its own element states — so on bytes 0.60.0 already
accepted, this build emits an outline record it emitted none of, and Markdown and HTML whose
heading levels differ. Three further changes move nothing and put on the wire what the tree
already knew and no consumer could read: **what kind of box** `measured_ink_boxes` has always
meant, **the bidi order** this engine never reorders, and **the document metadata** no reader
opens. The first two were open questions in the contract; the third was true and unsaid.

### The outline a document declares, and what kind of box this engine draws

**`/Outlines` is read** — `outlines-v1`. A PDF catalog's outline is a hierarchy the **author wrote
down**, so it is consumed rather than inferred, and `P14` — which refuses *role inferred from
presentation* — does not bear on a declaration. It lands as its own record on the representation,
never as `Node`s: a bookmark title is text no content stream painted, so it has no native locator
and North Star #4 requires one on every node. **The consequence is deliberate: an outline title is
not quotable.** `locate` and grounding both read `nodes`.

Measured on six gate documents carrying one: **2 273 entries**, per-document 1251/433/347/160/69/13
at declared depths 5/5/3/3/3/2, **zero unresolved destinations**. Every figure matches an
instrument that measured them before the reader existed.

**Four things it refuses.** A cycling `/First`/`/Next` is refused by name rather than followed or
truncated. The depth is the chain's own and is never renumbered. No section end is emitted — an
entry declares where one *begins*, and two entries in this corpus target a page *before* their
predecessor's, where an inferred end would run backwards. A title holding a byte in `0x80`–`0x9F`
is absent and counted, not guessed: that block is where PDFDocEncoding, Latin-1 and Windows-1252
disagree, and the table already in this tree is Windows-1252, which would turn `Backup –
Cryptographic` into `Backup … Cryptographic`.

**Nothing is dropped.** An unresolved destination and an undecodable title each leave the entry
emitted with that one part absent and counted. `outline-absent` says *this catalog names none*
where `capabilities.outlines` says *this profile looks*.

**The box now says what kind it is** — contract §5.3, open since the box existed, closed by
`text_box_rule: advance-over-font-envelope-v1`. No box changes shape. What changes is that the
artifact says what shape they were: the pen's advance along the baseline over the font's
ascent-to-descent envelope across it, which is **not glyph ink**. `capabilities.measured_ink_boxes`
is named for ink and says only that a box was produced — the same ambiguity row `L18` refuses in
another parser, carried here while refusing it there.

**Identity.** `REPRESENTATION_SCHEMA_VERSION` 0.6.0 → 0.7.0, `EXTRACT_SCHEMA_VERSION` 0.4.0 → 0.5.0,
and `profile_sha256` moves three times across these slices to `sha256:b41f27cab5…`, each move in the
move log with its reason. A capability flip is a **claim**, not a knob: an artifact from before
never opened the catalog and one from after either carries the entries or declares `outline-absent`.

### Right-to-left text: the artifact now says the order is the page's

A producer whose layout engine has resolved bidi draws Hebrew or Arabic in **visual** order, so a
run's text is the logical word reversed and `char_codes` carries the page's order beside it. This
engine applies no bidi algorithm anywhere — applying one would reorder characters no byte of the
page put in that order. The consequence belongs to the consumer: **a quote copied out of a viewer
matches this text, and a quote typed in logical order does not.**

Until now that lived only in `CAPABILITY.md`, in the fixture's manifest note and in two test
comments. All true, and none of it readable by anything consuming the artifact.
`right-to-left-not-reordered` is now on the wire, counting the runs affected.

**Document-scoped, and that is the difference from the two unconditional codes.**
`low-contrast-not-detected` and `document-metadata-not-read` ride every artifact because deciding
whether they *apply* would mean reading what the profile never reads. Here the reader already has
the text, so the condition is measurable — a document that draws no right-to-left scalar declares
nothing, which is what makes the declaration worth reading when it does appear.

**The test is a block test and the wording says so.** Unicode's `Bidi_Class` is the property that
answers *is this character right-to-left*, and this engine carries no Unicode character database.
The predicate reads three ranges — `U+0590`–`U+08FF`, `U+FB1D`–`U+FDFF`, `U+FE70`–`U+FEFF` — so it
also matches a few scalars in those blocks that are not themselves right-to-left; an Arabic-Indic
digit is `Bidi_Class` `AN`. Over-declaring a limitation is the safe direction, and the limitation
claims blocks rather than classes.

**What moves on the wire.** Measured old against new at the same version string over all 70 fixture
PDFs: **exactly one artifact moved** — `rtl-hebrew-visual-order` — and 69 did not. On that one,
nodes, pages, geometry and every other member of the assurance block are identical. `profile_sha256`
does **not** move: a limitation is not a profile field.

### The metadata nobody reads now says so, and the backend version is measured rather than typed

Three repairs, none of which changes what this engine extracts. Each closes a place where the
artifact — or the build behind it — asserted a discipline that nothing enforced.

**`document-metadata-not-read`, declared unconditionally.** Every format this engine reads carries
author-declared metadata — a PDF's `/Info` dictionary and `/Metadata` XMP stream, an OOXML
`docProps/`, an ODF `meta.xml`, an EPUB package document's `<dc:>` elements — and no reader opens
any of it for its values. That absence was in **neither** `CAPABILITY.md` table, among none of
`assurance.rs`'s codes, and behind no capability flag, while the same page closes with *"Everything
the engine could not do is **stated** — as a named limitation, a typed absence, or a counted
bucket."* It was the counterexample. The code is profile-scoped and unconditional, on
`low-contrast-not-detected`'s precedent: document scope means *declared only where it applies*, and
deciding that a document **has** no metadata would mean reading the metadata.

It rides every representation and every classification, all nine formats — the two artifact shapes
that carry an assurance block. **The Markdown, HTML and `locate` artifacts carry none**, so they say
nothing about it either way, and the `CAPABILITY.md` row says that rather than claiming every
artifact. `profile_sha256` does **not** move: limitations live in `assurance`, not in `Profile`. No
reader is built here, and the capability flag is deliberately deferred to the slice that ships one —
a flag claims *this profile looks*, and this profile does not look.

**The declared backend version is now the version the lock file resolves.**
`BackendIdentity::default` types `"0.44.0"` by hand while every manifest asks for
`lopdf = { version = "0.44.0", .. }` — a bare requirement, which is the caret range
`>=0.44.0, <0.45.0`. The literal was correct and nothing was keeping it correct: a `cargo update -p
lopdf` landing 0.44.1 would have moved the lock, moved the code that is built, and left every PDF
artifact declaring a backend it was not built with, with the whole suite green. The comment at that
literal already said *"Bumping the crate moves this string"* — a discipline, not a fact. The new
guard in `contract_invariants.rs` reads `Cargo.lock`, on
`no_renderer_has_entered_the_dependency_graph`'s precedent, and fails on the drift. The eight office
profiles never had this defect: their backend **is** this workspace, so they read
`env!("CARGO_PKG_VERSION")`. The PDF one has no such source.

**`ci/gate.sh` compares the oracle's commit instead of printing it.** The block resolved
`../ethos-oracle`, printed its short HEAD for a human to eyeball, and compared it to nothing; the
one identity test asserts only that `--version` exits 0 and is non-empty. `ci.yml`'s own comment
says why that is not an identity — *"`ethos --version` cannot tell two builds of one version
apart"* — and ends with a rule that lived in prose: *"move ../ethos-oracle to it before trusting
ci/gate.sh."* The gate now reads the 40-character `ETHOS_ORACLE_REF` out of the workflow, refuses an
off-pin or dirty checkout before step 1 rather than after a six-minute compile, and says which
sibling repository moved so *"the gate is red"* from `ci/release-preflight.sh` is not read as this
repository being red. An operator's own `ETHOS_BIN` still wins and is never second-guessed — the
test for it sits **above** the script's own export, which is the whole trick — and the bypass is now
announced rather than silent.

### The declaration, added after the projection

**A block the document called a heading that comes out as body text is now counted.** Until this,
the projection flattened it and the artifact said nothing at all — and
`docs/history/14-V2-SCOPE.md` §9's third standing rule is *"No silent drop and no silent repair"*.

Two codes in `coverage.structural_erasures`, not one:

- **`heading-level-unresolved-v1`** — the element stated no level. ODF makes `text:outline-level`
  optional and resolves an omitted one through an outline style in `styles.xml`, a part these
  readers declare unread on the same artifact. **A gap in what was read.**
- **`heading-level-unrepresentable-v1`** — it stated a depth neither target format has a place
  for. Markdown has six `#` depths and HTML six `<h>` elements. **Read perfectly well, nowhere to
  put it.**

`NON_TEXT_NODES_NOT_PROJECTED` draws exactly this line — *"Folding the two together would make one
count answer two questions"* — and here the difference is a date: a slice that opens `styles.xml`
drives the first toward zero on the same documents, and nothing will ever make `<h300>` an
element. One integer over both would tell a consumer deciding whether to wait for a better build of
this engine precisely the wrong thing.

Neither carries a `gfm-` prefix. The test, in `html.rs`'s own words, is not *"is the code named
`gfm-*`"* but *"does this projection commit that erasure"* — and `MCID_RUN_JOINS` already settled
the naming half: *"It is **not** a `GFM_*` code: GFM is not what causes it."* The names are
format-neutral on purpose: a DOCX `<w:pStyle>` whose built-in name lives in `word/styles.xml`
reaches `-unresolved-` with the same meaning and no rename.

**This ships under the same `markdown-blocks-v10` / `html-blocks-v10` as the projection above**,
folded into one identity move. Not one character of either projection changes here — but the
census *is* output, so `fixtures/office/presentation-pages/presentation.odp` does emit different
`ethos.markdown.v1` bytes than it did before either slice. One id rather than two because **no
release carries either half**: to every consumer that will ever exist the two are one change, and
an id that moved twice between tags would claim two comparability boundaries where there is one.
`profile_sha256` is `sha256:850e4fa3…`. Neither schema version moves — a code is a value inside an
existing key.

**What the fold costs, stated rather than hidden.** Between `d963edf` and the fold, `origin/main`
carried an intermediate `-v10` that projected ODF headings without counting the ones it flattened,
so two commits in this repository's own history emit different artifacts under one rule id — the
state a rule id exists to make impossible. It is accepted on one fact: **no artifact was ever
published under the intermediate.** No tag, no release, no distributed binary, source only. Anyone
who built `main` in that window and kept the output should re-run it.

**What counts nothing:** a `<text:p>`, whatever attribute rides along on it; a heading that
projected at its own depth; and a `<text:h>` whose text normalizes empty, which emits nothing at
all, so there is no paragraph it was flattened into.

### The projection

**A MINOR when it ships, because an emitter changed.** An ODT or ODP `<text:h>` now projects as
`# ` and `<h1>`..`<h6>` at the level the element itself states. Before this, every ODF heading
came out a bare paragraph: the reader put the *fact* of a heading on the wire and left
`text:outline-level` unread, so the projection had nothing to emit a depth from.

**The wire changes a 0.60.0 consumer sees:**

- **`markdown_rule` and `html_rule` moved to `markdown-blocks-v10` and `html-blocks-v10`**,
  together, for the reason they moved at `-v3` and `-v8`: the change is in `heading_level`, which
  both projections call. A bump rather than a new id — the evidence is the same as `/H2` and
  `<h2>` already carried, and what moved is how many formats can state it. **The same `-v10`
  also carries the erasure declaration above**, folded into one move: a consumer coming from
  0.60.0 sees `-v9` become `-v10`, once.
- **`OfficeParagraphAttributes` and `OfficeOdfShapeAttributes` each gain `outline_level`**, an
  optional integer, **absent** where the block stated no level. A block that stated none
  serialises exactly the bytes it did before the field existed, so no artifact of a document
  without ODF headings moves except through `profile_sha256`.
- **Nothing else.** No schema version moves, no declaration is added or removed, and no PDF
  document projects a different byte. `profile_sha256` is `sha256:850e4fa3…`.

**Three things it refuses, each of which would have been easier:**

- **An absent `text:outline-level` is not level 1.** ODF makes the attribute optional and a bare
  `<text:h>` takes its depth from an outline style in `styles.xml` — a part these readers declare
  they did not open, on the same artifact. A default here would put a number on the wire that came
  out of a part the record says nobody read, so a heading that stated no level projects as a
  paragraph. The ODP fixture is exactly this case and is tested as such.
- **A level past six projects as a paragraph.** ODF names no ceiling, so the reader carries
  `outline-level="300"` as written rather than clamping a document that is not broken; `#######`
  and `<h300>` are not things these formats have.
- **`capabilities.structural_locators` stays false.** The v2-S5 note that kept this field off the
  wire said reading it *"would put a document outline on the wire while `structural_locators` is
  false"*. An outline is a tree — a relation between nodes, which is what a structural locator
  addresses — and a level is one element's statement about itself, in the same grammar
  `OdfBlockKind::Heading` has been on this wire in since v2-S5. No parent, child or tree position
  is claimed.

**Not in scope, and why.** **DOCX** carries no heading at all and still does not: `docx.rs` has no
`Event::Empty` arm, and `<w:pStyle/>` and `<w:outlineLvl/>` are always self-closing, so they are
invisible to that reader as written — and `w:val="Heading1"` is a styleId, an author-chosen token,
where the built-in name ECMA-376 fixes lives in `<w:name>` inside `word/styles.xml`. Mapping the id
to a level without opening that part is matching a convention, not reading a declaration. **ODS**
reads the heading flag and discards it when the block closes, and `OfficeOdfCellAttributes` has
nowhere to put it, so a level there would be a qualifier outliving the thing it qualifies.

---

## [0.60.0] — one process from a document to its Markdown, and a block join the page's own space decides

**A MINOR, because an emitter changed.** Two things: `markdown` learned to take a source document
and run both stages in one process, and the undeclared block join learned that a gap narrower than
the space a page itself draws is not a word gap. The first changes no byte of any artifact; the
second changes the Markdown and HTML of every document whose fonts draw spaces and set type with
tracking, which is why both projection rule ids move. **The wire changes a 0.59.0 consumer sees:**

- **`markdown_rule` and `html_rule` move to `markdown-blocks-v9` and `html-blocks-v9`**, together,
  as they moved at `-v8`, because the join lives in `markdown` and `html` calls it. A document whose
  fonts draw no space at all projects byte for byte what `-v8` projected.
- **Nothing else.** No representation, extract, classification, grounding or locations artifact
  changes shape, no schema version moves, and no declaration is added or removed. `profile_sha256`
  is `sha256:53bb81a1…`.

**How it was measured.** Both changes were measured over the 200 opendataloader-bench documents
against the build before them, and the engine was profiled stage by stage before either was written
(`crates/ethos-parser-cli/tests/pipeline_cost.rs`, an ignored instrument). The full comparison,
including what was tried and reverted, is
[`docs/measurements/liteparse-head-to-head/README.md`](docs/measurements/liteparse-head-to-head/README.md)
§7.

### Added

- **`ethos-parser markdown --source <FILE>`** runs extraction and projection in one process. The
  artifact is **byte-identical** to `extract` piped into `markdown` — asserted on three fixtures in
  both projections, and checked by hand on 30 corpus documents — because it is the same two library
  calls under the same default profile. What it skips is serialising a 250 KB representation to
  JSON, writing it, reading it back, parsing it, re-verifying a fingerprint this process computed
  moments earlier, and a second process start. **Measured: 0.035 s to 0.020 s per document**, mean
  over 200 documents, at 9.4 MB of peak memory. The fingerprint is still verified on the record
  path, where the record came from a file this process did not write; that asymmetry is the point,
  and the equality test is what licenses it. `html` keeps its single input, which the equality test
  also asserts, so the asymmetry is deliberate.

### Changed

- **A gap narrower than the space the page draws is not a word gap.** `ink_sequenced` accepted a gap
  of at most 12 centipoints — a quantization epsilon sized for rounding — or one the reader had
  already filled with a space of its own. A page set with letter-spacing draws each glyph as its own
  run and leaves a few centipoints between the ink boxes, which is neither, so every letter became
  its own block: one bench document projected **944 blocks averaging 1.2 characters** where the page
  draws *"Once the slides are created"*. It now projects 48.

The measure is the page's own: the median advance of the runs it draws whose text is nothing but
whitespace, per font, per size. **It is not the gap epsilon 0.47.0 refused** — that would have been
a constant chosen to sit in a trough Latin has and CJK has not; this is measured per font per
document, and a font that draws no space supplies no measure and joins nothing new. The alternative
of falling back to one glyph's pitch was built and measured at NID 0.8696 against 0.8714, because it
swallows word spaces, and refused on that.

Over the 200 bench documents: **NID 0.8694 → 0.8714, MHS 0.3321 → 0.3353**, TEDS unchanged, 58
documents moved and none down.

### Not done, with the measurement that says why

Three gaps against another engine on that corpus stay open, and each was attempted or costed rather
than argued about:

- **Reading order** (0.8714 here). The repair
  [`reading-order-causes.md`](docs/measurements/opendataloader-bench/reading-order-causes.md)
  prescribes — peel a full-width band, then look for gutters in what remains — was built and
  measures **net −0.1042** over 4 documents. The 178 documents on the identity arm are not hiding
  columns; their content streams are out of order, and reordering those needs a rule that reorders
  on position alone, which `reading_order.rs` refuses in its header.
- **Headings** (0.3353 here). Decision #29's S5 font-weight clause was built: it reads the font's
  own `/FontDescriptor /Flags` ForceBold bit or a `/BaseFont` name saying Bold, and it buys MHS
  **0.3353 → 0.5198**. It costs both of §7.5's bounds — rate band 0.00%..10.15% against 5%, count
  bound breached on three documents — and the guard that would bound it has no gap to stand on: the
  bounded and breaching documents interleave on every share measured. Not shipped, twice measured
  ([`docs/measurements/headings/README.md`](docs/measurements/headings/README.md) §7, §7.1).
- **Tables** (0.1704 here). The 28 documents scoring zero are 2 whose truth transcribes a picture
  (OCR, which this profile refuses), 12 where a drawn grid was built and refused, 11 past the
  4,096-cell ceiling and 3 under the gutter floor. Fixing only the causes that cannot fabricate
  reaches about 0.60; going further needs the relaxation `table-gate-v1.md` records fabricating a
  table on five of eight gate documents.

---

## [0.59.0] — a tag this engine writes reads back as its own, a quote is located in a representation, and an untagged page's headings are read from its type

**A MINOR, because readers and emitters changed.** Three things are new. `tag` writes a structure
tree into an untagged PDF, and the reader reads that tree back as this engine's — `computed`, not an
author's, for as long as its `/EthosParser` attribute survives. `locate` answers where a string lies
in a representation. And an untagged PDF's headings are read from the type its lines are drawn in,
declared as such, and projected as `#` and `<h1>`. Beside them the reader refuses three ways a page
was lost without a word, says when the empty user password opened an encrypted document, and moves
the pen over a run it drops, and a DOCX reads one branch of an `<mc:AlternateContent>` instead of
all of them. **The wire changes a 0.58.0 consumer sees** each rest on a North Star decision of
2026-09-17 (#25–#31), except where a bullet says otherwise:

- **A `pdf_tagged` locator carries `derivation`**, `extracted` or `computed`, required and with no
  default. A 0.58.0 build refuses a representation that carries it (`unknown field derivation`), and
  this build refuses a 0.58.0 representation carrying any `pdf_tagged` locator — a run's, or an
  annotation's or widget's the tree cites by `/OBJR` — with `missing field derivation`. Both are
  exit 2 from the CLI as `engine: malformed representation: … [malformed]`, measured both ways
  against the 0.58.0 release binary, and a refusal from every MCP tool that takes a representation,
  before its fingerprint is checked. Office and untagged-PDF representations carry no such locator.
  The library's extract artifact moves the same way — its tagged runs' locators and its tagged-table
  records carry the field — so each build refuses the other's extract artifact of any tagged PDF.
- **A text run carries `inferred_heading` where the heading rule read its line as a heading**, and
  nothing where it did not. A 0.58.0 build refuses a representation carrying it, because text-run
  attributes deny unknown fields, and a library extract artifact carrying it too. A representation
  in which no heading was inferred carries no new key from this rule, and 0.58.0 reads it, as it
  read `leading-gap-two-blocks`'s.
- **The profile moves:** `struct_tree_rule` to `struct-tree-v2`, `markdown_rule` and `html_rule` to
  `markdown-blocks-v8` and `html-blocks-v8`, and two new fields, `locate_rule`
  (`locate-scalar-exact-v1`) and `heading_inference_rule` (`type-size-v2`), each
  `not-run-for-this-format` on the office profiles.
- **Five new declarations:** `structure-tree-engine-written`, `encrypted-empty-user-password` and
  `headings-inferred-from-type`, each on its decision; `block-subdivision-leading-gap-only` on every
  PDF representation, the block cut's own limits put on the wire, which no decision records; and
  `classify-reads-no-structure-tree` on every classification, this release's answer to the
  `classify`/`extract` disagreement #31 filed as a defect to fix. **Two rewritten details:**
  `untagged-structure-tree-absent`, on every representation of a PDF with no tree, because decision
  #29 made its old wording false; and `geometry-absent-not-groundable` where the only nodes without
  an ink box are of a kind that has none, a defect repair no decision records.
- **Two new outputs:** the `ethos.parser.locations.v0` artifact, and a PDF `tag` writes, stamped
  `ethos.parser.tags.v0`.

`schema_version` stays at 0.6.0 and the extract artifact's at 0.4.0, on the precedent of 0.55.0 and
0.58.0: a MINOR whose wire change is named here and refused by the parser, not a shape bump.
`profile_sha256` is `sha256:91a42807…`.

**How it was measured.** Every engine change but one was compared against the build before it at the
same version string, so each count below is that change's own; the empty-password declaration's zero
is a qpdf count of the corpus. The reader fixes were compared over up to 311 PDFs — the 58 engine
fixtures, the 8 gate documents, the 35 oracle fixtures, the 10 gate-zero documents and 200
opendataloader-bench documents — by exit code and artifact digest, and categorised where a byte
moved. The writer's round trip ran over 293 documents; the heading rule's false-positive bound was
measured on the 11 documents whose authors declare headings and its MHS band on the 107 of the 200
bench documents whose ground truth holds a heading; `locate`'s ceiling was measured at the ceiling.
The eight gate documents' representations, Markdown and HTML were compared byte for byte across the
heading rule, 1.7 GB and 350 MB of them. Office output changes in the two projection rule ids its
Markdown and HTML carry, which are stamped from the PDF profile (`OPEN-WORK.md` §6), and where a
DOCX holds an `<mc:AlternateContent>` with text in a branch, which no document in any corpus here
does — beside the digests and version strings every release moves.

### Added

- **`ethos-parser tag <pdf>`, the tenth subcommand: a structure tree this engine writes, and reads
  back as its own** (v2.2's second clause; decisions #23 and #25–#27). It writes one `/Document` and
  one `/Div` for each block of the reading-order cut, in reading order, each `/Div` carrying an
  attribute object owned by `/EthosParser` with `/Derivation /Computed`; the page's text operators
  are enclosed in marked-content sequences spliced into its content stream, with a parent tree and a
  stamp naming the source, the profile and the version. No `/MarkInfo` is written. It fills absence
  only: a document with a `/StructTreeRoot`, its own output included, is refused, and so is
  everything it cannot place — marked-content ids with no tree, inline or behind a named property
  list, a named property list that resolves to nothing, an encrypted document, a content stream
  under a filter other than none or `FlateDecode` or one that does not decode to its end, bytes its
  tokeniser cannot account for, an operator whose runs the cut put in two blocks, an object carrying
  `/StructParents` with no tree, a page left unread, a document with no block — each by name and
  before a byte is written. **Every output is extracted again before it is returned**, and a moved
  run, binding, declaration, element or parent-tree entry is a refusal rather than an output. Over
  293 documents — the 58 engine fixtures, the 35 oracle fixtures and 200 opendataloader-bench
  documents — **129 tagged and 164 refused**, 146 of the refusals bench documents that are PyPDF2
  page splits, which kept their marked-content ids and lost their tree. On the 129: `extract` binds
  41,208 of 41,209 runs `computed` under `Document/Div` (the other is page furniture); `ground`,
  `markdown` and `html` each equal the original's on 129 of 129; `grounding-check` finds all 129
  valid; Ethos `verify` agrees on the 122 it can compare; a second `tag` is byte-identical on 129 of
  129; and `qpdf --check` exits 0 on every output. `tag` is not offered over MCP or the SDKs (#26).
  **The guarantee is this engine's alone:** 0.58.0, run as `extract` over the same 129 outputs,
  reads every written `/Div` as an author's, and so will any reader that does not know the owner, or
  this one if a tool strips the attribute object — read a tagged PDF with this version or later
  where the difference matters.
- **The reader reads a tag this engine wrote as its own.** Attribute objects under `/A` and through
  `/ClassMap` are read; an element owned by `/EthosParser` must say `/Derivation /Computed` or the
  document is refused as malformed; its runs bind `pdf_tagged` with `derivation: computed`; the
  document declares `structure-tree-engine-written`, with the element count, the bound runs and the
  rule; and the projections read an engine-written sequence as no declaration, so a tagged
  document's Markdown, HTML and grounding are its untagged original's.
- **`ethos-parser locate <representation> --quote-file <FILE>`, the eleventh subcommand** — an
  `ethos.parser.locations.v0` artifact, an MCP `locate` tool and `locate()` in both SDKs (decision
  #30). It answers where a string lies in a representation: every occurrence, as node ids, character
  offsets in Unicode scalars and the representation's own geometry for the nodes touched. The match
  rule is `locate-scalar-exact-v1`, code-point-exact, on the profile and named on every artifact; a
  match may join runs inside one block of the reading-order cut and never across two. **Exit 0
  whether the string occurs or not, 2 when an input cannot be read or is refused — an empty quote,
  one over 16,384 bytes or not UTF-8, a representation that fails its fingerprint — and never 1**: a
  string that occurs nowhere is an empty answer, because an exit code meaning *not found* is one
  step from a verdict. The quote is read verbatim from a file, because argv cannot carry every
  string a representation holds. The MCP tool's summary is counts only; the SDKs call the binary
  rather than port the rule; the LangChain toolkits stay at three tools. **It emits no verdict, no
  boolean and no score, and its match rule is not the verifier's** — `docs/26-LOCATE-SCOPE.md` §4.2
  records the five places the verifier resolves a quote differently. **Measured:** past 1,000,000
  occurrences every locator is withheld; at the ceiling the artifact is 133,778,286 bytes (127.6
  MiB) and costs 503 MiB of peak memory and 2.09 s. On each of the eight gate documents, a 60-scalar
  line lifted from its own text occurs exactly once, and a call costs about 20 ms plus the
  representation read at 80 MB/s — the search is a rounding error beside it.
- **Headings read from type, on a PDF that declares no structure** (decision #29). A line whose
  every run with a measurable rendered em is at least six fifths of the document's body em is a
  level-one heading: the run carries `inferred_heading`, the document declares
  `headings-inferred-from-type` with the line count, the rule and the body reference measured, and
  Markdown writes `# ` and HTML `<h1>`. The body em is the larger of the most common rendered size
  and the largest size holding at least a twentieth of the body characters on at least ten lines, so
  dense small type that outweighs a document's prose is not taken for the body. It reads the
  rendered em and not `Tf`'s operand, which is one value on 87 of the 200 bench documents. It runs
  only on a document with no structure tree or one this engine wrote; wherever an author declared
  structure, nothing changes. **Measured** on the eleven documents whose authors declare headings,
  with the tree stripped: a false-positive rate of **0.00%..4.61%**, worst `cfpb-home-loan-toolkit`,
  and 147 false of the 253 lines it read as headings, most of them real headings the producer tagged
  `/P`; no document carries more false headings than its author declared except `nist-sp-800-218`,
  whose title — 10 lines on the cover and the title page, tagged `/P`, against 7 declared — the
  owner accepted. On opendataloader-bench MHS rises **0.0000 → 0.3321** (band 0.0000..0.9986, median
  0.1490, worst `01030000000001`, first by name of the 50 still at 0.0000); NID moves 0.8697 →
  0.8694, a text effect of the `# ` alone, and TEDS does not move. The rule leaves the eight gate
  documents, which all declare structure, byte-identical apart from their digests and rule ids.
- **`encrypted-empty-user-password`**, document-scoped, from `extract` and `classify` (decision
  #31): a document whose user password is empty was read exactly as a plaintext one, because `lopdf`
  authenticates the empty password and removes `/Encrypt` before this engine looks. The declaration
  says the bytes are ciphertext, that nothing was withheld, that `source.sha256` binds to the
  ciphertext, and that no permission is enforced. Of 311 PDFs, qpdf finds 1 encrypted and it needs a
  password, so no corpus artifact moves.
- **`classify-reads-no-structure-tree`** on every classification, for the disagreement decision #31
  filed as a defect to fix: classification reads no structure tree and interprets no text, so its
  exit 0 does not predict that `extract` will succeed — measured on `tagged-cycle`, which classifies
  cleanly and is refused by `extract`. `classify --help` says the same. 308 of 311 classify
  artifacts grow by exactly 554 bytes; the other 3 are refusals, which write no artifact.
- **`block-subdivision-leading-gap-only`** on every PDF representation: the block cut's four limits,
  which stood only in `blocks.rs`, are on the wire — whitespace only, no indent branch, 63.7% of
  real paragraph breaks found at 100% precision on the one gate document able to label them, and a
  block is not a paragraph. It adds 1,425 bytes to each representation.
- **A right-to-left fixture**, `rtl-hebrew-visual-order`, and a measured statement in
  `CAPABILITY.md`: a producer that has resolved bidi draws Hebrew in visual order, so the run's text
  is the logical word reversed, as the page draws it. No limitation fires. Whether an artifact
  should declare that is the owner's question (`OPEN-WORK.md` §4).

### Changed

- **`derivation` costs 3.2% (`irs-fw9`) to 4.7% (`nist-sp-800-218`) of a gate document's
  representation**, median 4.3%: 25 bytes per `pdf_tagged` locator, 41.2 MB of `nist-sp-800-53Ar5`'s
  1.04 GB. Every existing tagged representation carries it as `extracted`.
- **`untagged-structure-tree-absent`'s detail** said nothing is inferred and that a heading guessed
  from type would be indistinguishable from an author's. Both stopped being true with decision #29,
  and the detail now says what is, so every representation of a PDF with no tree, and everything
  projected from one, moves, whether or not a heading is found in it.
- **`geometry-absent-not-groundable` states the population it has.** Where every text run carried a
  box, it still opened on *"0 of N text node(s) … carry no ink box"* over three zero reasons. Such a
  document now gets a detail naming the kind — an annotation, a form field or an image — and no text
  sentence. 34 extract artifacts move, each 1,063 to 1,066 bytes shorter: the 26 bench documents
  0.58.0's census named and 8 engine fixtures.
- **An empty `/ToUnicode` destination is accepted, on measurement**, and `scalar_code_mismatch`'s
  documentation says that false does not mean codes and characters align one to one: an empty
  destination can offset a ligature's two scalars. Over 311 PDFs — 40,339 `bfchar` entries and 2,806
  `bfrange` rows — not one destination is empty, so no artifact moves.
- **`markdown-blocks-v8` and `html-blocks-v8`**, for the inferred heading: the only input that
  projects differently is a run carrying `inferred_heading`.
- **The Rust library's surface changes in ways that break source.** `MARKDOWN_RULE_BLOCKS_V7` and
  `HTML_RULE_BLOCKS_V7` are renamed `_V8`, and public structs gain fields — `derivation` on
  `PdfTaggedLocator` and the tagged-table record, `inferred_heading` on the text-run attributes and
  the extract's `TextRun`, and `Profile`'s two new rules — so a struct literal naming them stops
  compiling. `write_tags`, `TAGS_ARTIFACT_TYPE`, `locate` with its types and limits,
  `STRUCT_TREE_RULE_V2` and `HEADING_INFERENCE_RULE_V2` are new. Nothing is on crates.io, and
  whether a change of this kind needs more than a MINOR is open (`OPEN-WORK.md` §4).
- **`extract --max-pages`'s help** restates its sizing rule as `docs/measurements/memory-ceiling/`
  §15 re-measured it at 0.58.0.

### Fixed

- **A document with a page `lopdf` would read in part, or panic on, is refused by `extract`, naming
  the page** — exit 2 and no artifact, where the page was read as whatever came back — and
  `classify` counts nothing on such a page, and no longer aborts on it. Three shapes: an inline
  image with neither a colour space nor `/IM true` panicked inside `lopdf`'s decoder, and the
  release build aborts on a panic — an MCP server with it; the decoder stopped at the first
  operation it could not parse and returned what came before as the whole page; and a `FlateDecode`
  stream cut or corrupt part way inflated to what came before the damage and was returned as a
  success. Over 311 documents 0 of 622 `extract` and `classify` answers moved, and the cost on
  `nist-sp-800-53Ar5` is 32.46 s → 32.57 s. **The first corpus example arrived the next day:** of
  a private corpus's 981 born-digital pages, one is now refused where the build before wrote an artifact
  of a page whose 125,718-byte content stream was dropped after its fourth byte.
- **A run dropped at an undecodable code still moves the pen.** The loop returned at the code,
  leaving the text matrix where it stood, so every later run of the text object was reported a
  dropped run's width to the left of where the page draws it. Ghostscript 10.06 draws the later text
  in the same place whether the dropped code decodes or not, and the engine now reports it there. Of
  311 documents 19 move — 11 bench, 6 gate, 2 gate-zero — and of their 4,381,031 runs, 66,280 (1.5%)
  move, all horizontally: rightward by up to 274.86 pt (`nist-sp-800-53Ar5`), and on 7 documents
  also leftward, by at most 1.21 pt, where a dropped run's net advance is negative; no text, run
  count or advance changes, and no classify artifact moves.
- **A DOCX reads one branch of an `<mc:AlternateContent>`.** Every `<w:t>` was collected whatever
  its ancestry, so a phrase written once as a drawing and again as VML reached the artifact at two
  citable addresses. The first `<mc:Choice>` is read, the rest are counted in
  `office-parts-not-read` when they held text, and paragraph and run addresses still count the
  skipped branch, as a consumer counting the file's own elements would. No document in any corpus
  here carries the element, and no in-tree artifact moves.

### Build and release

- **`release-artifacts.yml` builds the Linux and Windows binaries** — and macOS on both
  architectures — on a `v*` tag or by hand, executes each over the eight gate documents where it was
  built, and labels a target `verified` only when every fingerprint is byte-identical across the
  runners. It publishes nothing. 0.59.0 is the first version it can build: 0.58.0's commit predates
  it. As first pushed the file was invalid on GitHub, which reads no `matrix` in a job-level `if:`;
  a `plan` job now filters the targets.
- **`cross-os-digests` and `cross-os-identity`** build the release engine on Linux, macOS and
  Windows and fail if the artifact digests differ by a byte. Their first run, at `791f0fe`, was
  green: 81 documents, 320 of 324 digests produced. They now cover 84 documents.
- **The two forbidden-token greps run in CI's `check` job**, so a push to `main` runs them.

### Not done

- **The heading rule's font-name clause** is not built: adding it to the size clause measured 91.7%
  recall at up to 15.76% false positives on a stand-in signal, the ink-box height — three times the
  bound — and it stays a conditional slice.
- **Decorative large glyphs** — private-use icons, a lone `$`, a drop cap on its own line — can be
  read as headings. Refusing a line with no letters is recorded and not built. **One level only**:
  every heading the bench labels is level one, and its evaluator flattens levels, so a second level
  could not be measured.
- **`tag` refuses 146 of the 200 bench documents**, all PyPDF2 page splits carrying marked-content
  ids without a tree — 98 refused on those ids, 48 first on a `/StructParents` key with no tree;
  that count is the owner's to weigh against `docs/23` §3.6 row 2. And 6 of 4,116 reals outside
  content streams, in 2 PyPDF2 documents, do not survive `f32` below the ninth significant digit
  when a tagged file is written.
- **`LZWDecode` and `ASCII85Decode` partial output** is still read on the extract path, as `lopdf`
  returns it; no page of any corpus here carries either filter (`OPEN-WORK.md` §6).
- **No committed fixture** carries an `<mc:AlternateContent>`, a scalar outside the Basic
  Multilingual Plane or a combining mark; unit tests hold those paths.

---

## [0.58.0] — every PDF span says where its text lies, and turned text is boxed along its baseline

**A MINOR, because readers and emitters changed.** Every span a PDF grounding artifact carries now
has `char_start` and `char_end`, so Ethos reports no `missing_char_offsets` on it. Text turned by
its text matrix or its CTM gets a box along its own baseline, where it had no box or an upright one
— `/Rotate` text too, though the only such run in any corpus runs past its page and so now carries
none — and a baseline along neither axis gets a new typed absence, `not_axis_aligned`. Word
spacing no longer reaches a two-byte code, a `TJ` gap writes a space only after text drawn since the
pen was placed, a Type 3 font's height is refused where its `/FontMatrix` vertical is not the
default, and `classify` and `overlay` read under the 2 GiB source ceiling. The reader changes answer
the six defects [`docs/22-WORD-BOXES-SCOPE.md`](docs/22-WORD-BOXES-SCOPE.md) §9 recorded: four
fixed, one refused rather than mapped, and one a documentation defect, corrected in the contract.
**Two wire changes a 0.57.0 consumer sees, both accepted by the owner on 2026-09-16:**
`capabilities.char_offsets` is true in the PDF profile and every PDF representation, and on a PDF
grounding artifact that carries spans; and a 0.57.0 reader refuses a representation carrying
`not_axis_aligned`, which no real document measured carries. `profile_sha256` is
`sha256:0a739a77…`, moved for the `char_offsets` flip and for the version.

**How it was measured.** Every engine change but the source-ceiling one was byte-compared across
`extract`, `classify`, `overlay`, `ground`, `markdown`, `html` and every exit code, over 322 to 351
PDFs — the gate documents, the engine and oracle fixtures, the gate-zero corpus, 200
opendataloader-bench documents, synthetic probes and, for the Type 3 change, Ghostscript, matplotlib
and Chrome Type 3 files. The source-ceiling change compared `classify` and `overlay` — exit code,
stdout and stderr — over the 86 committed PDFs. The rotated-text fix was compared against 0.57.0 as
released, and every other change against the build before it at the same version string, so each
count below is that change's own. Office output changes only in one limitation detail, beside the
digests and version strings every release moves.

### Changed

- **Every span in a PDF grounding artifact says where its text lies in its element's.** `char_start`
  is inclusive and `char_end` exclusive, counted in **Unicode scalars** — not UTF-8 bytes, not
  UTF-16 code units, not character codes — which is the unit `ethos.grounding.v1` slices an
  element's text by. The cursor counts every member of the block, a run with no box included,
  because its characters are still the element's; a space the reader synthesized counts as one. An
  artifact claims `char_offsets` only while it carries spans: **past the million-span cap it carries
  neither**, because the schema refuses offsets without spans, so the flip changes no byte of
  `nist-sp-800-53Ar5`'s grounding artifact, and `ground`'s notice on such a document now names
  `char_offsets` as false beside `spans`. On `irs-fw9`, Ethos `verify` returns all five checks with
  the status and evidence it returned before, and drops `missing_char_offsets` with the
  `capability_limited` warning it was the only cause of. `char-offsets-not-emitted` leaves the PDF
  profile's limitations; the eight page-less profiles keep `char_offsets: false`, and their detail
  for it no longer gives the spent `0..len` reason — the one limitation detail every Office
  representation changes; Office grounding artifacts are byte-identical at equal version. Against
  the build before it, over 328 PDFs: 324 grounding artifacts gained an offset pair on each of their
  2,447,419 spans and nothing else — stripping the offsets and resetting the flag gives the base
  bytes on all 324 — and no node, box, id or text moved anywhere. Recomputed out of tree from the
  base representation, 0 of the 2,447,419 disagree; 280,617 spans carry an offset pair a UTF-8 byte
  cursor would have written differently. Both checkers call all 324 `valid` and `matched`. **The
  cost: artifacts grow 29.9%** (251.6 MB → 326.8 MB over the 324; `nist-sp-800-161r1` 53.37 → 69.23
  MB; the largest 100.25 → 130.46 MB, none within 10% of the 256 MiB ceiling; no growth against
  0.57.0 as released, whose artifacts also lack the rotated-text fix's new spans, is recorded), and
  **validation costs more**, because both checkers collect an element's characters once per span:
  `grounding-check` on `161r1` 0.29 → 0.53 s, Ethos 0.72 → 1.07 s, and `ground` 2.72 → 2.87 s. The
  schema bounds the worst case: a synthetic million one-scalar spans in 61 maximum-length elements
  takes `grounding-check` from 0.55–0.81 s to 9.59–14.45 s, and Ethos from 1.32–1.92 s to
  10.66–15.80 s. **A 0.57.0 representation grounds without offsets**: `ground` follows the claim the
  representation itself makes, which 0.57.0 wrote as false, so re-extract to get them. Proven by
  `char_offsets_index_the_element_text_in_unicode_scalars`, where the real `extract` and `ground`
  write the artifact and the pinned Ethos decides; its negative control writes a byte cursor's
  offset and both checkers answer `invalid_offsets`. A MINOR.

### Fixed

- **Turned text gets a box along its own baseline, and a baseline off both axes says so (§9 items 1
  and 2).** A run's box was built from its advance, which reads only the text matrix's `e`: text
  turned or mirrored by its text matrix advanced 0 or less and was typed `no_ink_to_measure`, the
  absence that says nothing was drawn, and text turned by its CTM or `/Rotate` got an upright box
  laid along x. The box now follows the pen's travel as a vector through the text matrix, the CTM
  and `/Rotate`, on the side the glyph tops point; upright boxes are bit for bit 0.57.0's. Against
  0.57.0 — 340 PDFs, and `nist-sp-800-53Ar5` alone — 39 documents changed, `classify` and `overlay`
  on none, and no node's text, order, parent, attributes, findings or locator moved:
  - `no_ink_to_measure` → measured, every box vertical and every advance still ≤ 0: 31,699 runs on
    the seven gate documents, 4,685 on `nist-sp-800-53Ar5`, 30,773 on gate-zero and 74 on
    opendataloader-bench;
  - measured upright → measured vertical: 52,644, all `nist-sp-800-53Ar5`'s margin note;
  - → `not_axis_aligned`: 0 on every corpus measured; the new engine fixture
    `rotated-and-mirrored-text` and two probes carry it by construction;
  - measured → `measured_off_page`: conformance `rotation-90` and its gate-zero copy, the only
    `/Rotate` text in any corpus. Its turned box runs 1.04 pt past its page — Ethos's own layout for
    that fixture runs past it too — so it loses its wrongly horizontal grounding element instead of
    gaining a box, and the limitation's off-page sentence now says its origin is on the page.

  Grounding gains the newly measured runs — `nist-sp-800-207` 3,532 → 6,332 elements, `-161r1`
  30,202 → 47,412, `nist-sp-800-53Ar5` 49,525 → 54,172 — and every changed artifact is valid and
  matched under both checkers, with identical reports. Markdown and HTML differ only in
  `representation_sha256`; `ground`'s stderr count of omitted nodes moves by each document's
  transitions; `extract` on `nist-sp-800-161r1` and `-53Ar5` costs the same time and memory. An
  independent reader, run out of tree because it is AGPL (decision #14), counts the same vertical
  non-whitespace characters, page by page, as now sit in runs with a vertical box on the five gate
  and two bench documents it was compared on, and 60,043 of 60,066 on `nist-sp-800-53Ar5`, the 23
  being page 47 text neither build extracts. **New: `GeometryAbsence::NotAxisAligned`, wire
  `not_axis_aligned`** — measured, not a declarable limitation, not groundable. **Breaking in the
  way a MINOR allows:** `GeometryAbsence` is not `#[non_exhaustive]`, so an exhaustive match
  downstream stops compiling, and a 0.57.0 reader refuses a representation that carries it. **Not
  fixed:** `PdfLocator::advance` still measures along the text matrix's x before rotation, so on a
  CTM- or `/Rotate`-turned page it disagrees with the box, and every run above that went from
  `no_ink_to_measure` to a vertical box still advances 0 or less, so origin plus advance gives no
  extent there — a known defect, recorded on the field and in docs/22.
  `docs/measurements/rotated-text/` holds the instruments. A MINOR.

- **Word spacing reaches only a simple font's code 32 (§9 item 3).** A composite font's two-byte
  code `<0020>` took `Tw`, against PDF 32000-1 §9.3.3, so its run's advance and box were off by `Tw`
  and every later glyph on the line moved with it. Over 327 PDFs one real document moved: gate-zero
  `cfpb-home-loan-toolkit` page 17 shows `=` as `<0020>` under `-0.017 Tw`, so that run's advance
  goes 713 → 731 centipoints and the nine runs after it on the line move 0.187 pt right, onto the
  origins an independent reader draws them at. Its grounding re-boxes 10 elements and 10 spans with
  counts unchanged, and its Markdown and HTML differ only in `representation_sha256`. The other six
  documents that changed are synthetic probes: among them a lone zero-width `<0020>`, which had a
  `Measured` box made only of `Tw`, and negative `Tw`, which had typed a drawn glyph
  `no_ink_to_measure`. Nothing changed on the eight gate documents or the 200 bench documents, and
  simple fonts are bit for bit unchanged. A MINOR.

- **A `TJ` gap writes its space only after text drawn since the pen was placed (§9 item 4).** A `TJ`
  number at the space threshold wrote a flagged space onto whichever run was shown last, even after
  `Tm`, `Td` or another operator had placed the pen again, so a producer re-placing the pen on the
  same line got a space it never drew: 'i ncluded', 'Y OUR', 'Gar cía'. Over 322 PDFs, 60 runs in 6
  documents lose their space — `nist-sp-800-161r1` 44, `-171r3` 3, gate-zero
  `cfpb-home-loan-toolkit` 8, and opendataloader-bench `01030000000001`, `…02` and `…04` 2, 1 and
  2 — and 47 of the 189 synthesized spaces on the seven gate documents are gone. No box, id or count
  of nodes, elements or spans moves, and `classify`, `overlay` and every exit code are identical.
  Each of the 60 runs' `scalar_code_mismatch` goes true → false, and the Markdown and HTML coverage
  counts `whitespace-collapsed-v1` and `source_chars_in_representation` fall by each document's
  lost spaces. **Two tagged table cells in `cfpb-home-loan-toolkit` change text** ('“I f I lock' →
  '“If I lock', '“C an you' → '“Can you', and '“H ow' → '“How' twice), so
  `fixtures/labelled/table-truth.json` was regenerated: exactly those four spaces, and every table
  score is unchanged. **One Markdown and HTML block break is new:** `nist-sp-800-171r3`'s 'ad d'
  becomes 'ad' ‖ 'd', because with the invented space gone the declared path's ink-contiguity test
  refuses a 17-centipoint gap, the same test that already splits the rest of that word. Both forms
  read two words, the new one invents no character, and grounding reads the word whole. A MINOR.

- **A Type 3 font keeps its height only where its `/FontMatrix` leaves the vertical at the default —
  refused, not mapped (§9 item 6).** A Type 3 font's ascent and descent were read as thousandths of
  an em whatever its matrix said, so a 10 pt probe under a 0.01 matrix got a box 0.9 pt tall.
  Nothing in a Type 3 font says which units its descriptor uses, and producers disagree: LibreOffice
  7.5 and 7.6 write thousandths of text space under a 1/UPEM matrix, where carrying the envelope
  through the matrix would shrink an exact 12 pt box to 5.86 pt (read in its source, measured only
  on a probe built from it). So where the matrix's b, d or f is not the default, the font's runs
  that draw ink are `not_reported_by_reader`, and their advances are unchanged. Over 351 PDFs, 17
  documents changed, every one a synthetic probe; **no real document in any corpus moved**, and
  `ci/artifact-bytes.py` is identical over all 272 fixture artifacts. Withdrawn with the wrong
  boxes: a right one on a LibreOffice 7.5/7.6-era Type 3 font, which no corpus holds. The
  not-groundable limitation's "no `/FontBBox`" is false for these runs and is kept, because
  rewording it moves nearly every PDF artifact. A MINOR.

- **`classify` and `overlay` read their input under the 2 GiB source ceiling.** Both opened their
  PDF with `Document::open`, whose read has no bound, so the ceiling 0.56.0 put on every other
  path-reading command never reached them — the gap 0.56.0's entry named. On 0.57.0,
  `classify /dev/zero` held 5.2 GiB after two seconds and `overlay /dev/zero` 12.8 GiB, both still
  reading when killed. Both now read as `extract` does: a file over 2 GiB is refused from its
  metadata without being read, and a source with no size is refused one byte past the ceiling, exit
  2, `resource_limit`. Exit code, stdout and stderr are equal to 0.57.0's on all 86 committed PDFs,
  and peak memory is within noise. The library's `Document::open` is unchanged. A refusal where
  0.57.0 read without limit, so a MINOR on its own.

- **The contract describes the box this engine emits, and a ligature was never the defect (§9 item
  5).** `docs/01-CONTRACT.md` §5.3 said the engine *"emits measured ink boxes only, from the
  embedded font program or the font descriptor"*. The box is the font's ascent-to-descent envelope
  stretched over the pen's travel — the construction §5.3 itself names as the one to avoid — and its
  sources include `/FontBBox` and the standard-14 AFMs. §5.3 now describes that box, and records,
  without deciding, that nothing on the wire declares a box's kind and that §6's versioned rule for
  it is not in the profile; §5.1, §6, §10, `docs/CAPABILITY.md` and the doc comments that repeated
  the claim are corrected with it. A run holding a code that decodes to several characters is its
  own advance wide, because each code advances the pen once by its own width: all 29 in
  `nist-sp-800-53Ar5` (26 exactly, 3 within the centipoint that quantizing two edges allows) and all
  608 in 79 of the 200 opendataloader-bench documents (473 exactly, 135 within it). The conformance
  ligature run's advance is now pinned at 9600, and a unit test pins one advance per code. **Not
  pinned: the box's own width.** No fixture carries a measured box on a multi-character code, so a
  reader spanning the box over the run's letters would pass every test and is caught only by
  `docs/measurements/word-boxes/ligatures.py`; closing it needs a new fixture. **0.55.0's entry was
  wrong the same way:** it said `scalar_code_mismatch` flags exactly a code that decodes to more
  than one character, but it compares two counts, so a synthesized character sets it too — 15,164 of
  the 15,772 flagged bench runs are synthesized-only. No emitted byte moves: 323 PDFs are
  byte-identical against the build before it. A PATCH on its own.

### Not done

- **Word boxes are refused, on measurement**
  ([`docs/22-WORD-BOXES-SCOPE.md`](docs/22-WORD-BOXES-SCOPE.md) §7 names what reopens them). The
  pinned verifier resolves a quote to the element before any span, so a word box changes a result
  only for a claim naming its `span_id` or a page-only `value` equal to the word, and every claim
  this repository verifies cites by element.
- Left open, each recorded in [`docs/OPEN-WORK.md`](docs/OPEN-WORK.md): `advance` measured before
  rotation; a run dropped at an undecodable code stopping the pen short, so later runs on its line
  sit left of where they are drawn; a code whose `/ToUnicode` destination is empty decoding to no
  character, which can hide a ligature from `scalar_code_mismatch`; how a text-run box declares its
  kind, and whether the liteparse refusal's Wall 2 and §5.3's "wrong for a citation highlight"
  should be re-taken now that both apply to this engine's own box;
  `docs/draft-schemas/derivation-class.draft.json` still saying "ink boxes from font metrics"; the
  semver policy for `GeometryAbsence` growing without `#[non_exhaustive]`; Office Markdown and HTML
  stamping the PDF default profile's `profile_sha256`; and the table accuracy print reading 69‰
  where `table-gate-v1.md` records 70‰, a gap older than this release.

---

## [0.57.0] — `grounding-check` answers as Ethos does, in a third of the memory

**A MINOR, because a reader's output changed.** `grounding-check` gives Ethos v0.6.0's report byte for
byte on a valid artifact, and its verdict, error code and path on an invalid one, on every input
measured; on 198 of 3,681 mutated artifacts 0.56.0 gave a different code or path. **Every artifact
0.56.0 judged valid gets a byte-identical report** — 162 of 162 in that corpus — unless it is bound
to a source over 256 MiB (below). Of the 3,519 invalid ones, 1,352 keep their report byte for byte
and 1,969 keep code and path but not `message`: 1,379 fixed sentences now quote the parser
(`array limit exceeded at line 1 column …`), 492 type and missing-field errors lose their
`at line … column …`, and 97 repeated fields read `duplicate object key` where they named the field.
`profile_sha256` is `sha256:de706c10…`, moved by the version alone.

**And lighter.** On a valid artifact `grounding-check` peaks at 3.8–4.1× its input where it peaked at
13.2–13.5×, and is 44–47% faster; one refused while scanning, as 53Ar5 is for its spans, now costs
about its own size. The oracle pin moved to Ethos v0.6.0, so the test suite checks page-less
artifacts against the pinned verifier for the first time.

### Fixed

- **`grounding-check` answers as Ethos v0.6.0 does, fault for fault.** It re-implemented
  `parse_grounding_json` from its rules rather than its walk, and differed wherever the rules did not
  decide the order. The single faults 0.56.0 reported differently:
  - an integer at `i64::MIN`: `limit_exceeded` became `invalid_field`, `invalid_invariant` or
    `invalid_bbox` in a release build, because `i64::abs` wrapped — and a debug build panicked;
  - an array past a million items was `limit_exceeded` at `/tables/N/cells` for cells, rather than at
    `/`; past a million spans, elements or pages only the message changed;
  - nesting 128 levels deep or more was `invalid_json`, not `limit_exceeded`;
  - a fixed-length array with an extra item, such as a five-number `bbox`, was `invalid_json`, not
    `invalid_field`;
  - a type error quoting a string that contains `EOF`, `trailing` or `invalid unicode` was
    `invalid_json`, and one quoting `unknown field` was `invalid_field` where Ethos, which classifies
    by the error's text, says `unknown_field` — this follows Ethos, quirk included;
  - a repeated unknown key was `unknown_field`, not `duplicate_key`;
  - an artifact written as a JSON array without `spans` or `tables` was `invalid_field` where Ethos
    reports it valid, or its real fault;
  - in a `cargo test --workspace` build, of two unknown keys the one first in the bytes was named,
    not the one first in sorted order.

  So were artifacts with two faults where 0.56.0 named the one its rules checked first — a million
  and one items under an unknown key was `unknown_field` — and Ethos names whichever the bytes reach
  first. The checker now runs Ethos's walk: one visitor holds its value rules and messages; a scan
  that builds nothing, then the typed parse, still answers every artifact that parses; one that does
  not is answered by a pass that names the first refusal without building, or, when there is none, by
  Ethos's build with each object's keys sorted the way its map iterates. Library callers of
  `grounding_check` get the same codes, paths and messages, and **`GroundingSource`'s `spans` and
  `tables` now default when absent**, as Ethos's do, so an array-form artifact without them
  deserializes where it failed — a reader change. Against Ethos v0.6.0: the 198 of 3,681 disagree no
  longer, and no input that agreed disagrees now; 19 of 1,645 page-less and PDF mutations became 0 of
  1,866; an adversarial search built more than 25,000 inputs to break the claim and found no
  divergence in the checker. Fifteen cases are pinned in a unit test with every expectation read from
  `ethos grounding check`, and eight join the oracle's adversarial test, which fails against 0.56.0's
  code. Not copied: Ethos's `grounding check <path> -V` exits 0 without checking anything. A MINOR.

- **`grounding-check` reads `--source-artifact` when Ethos does: only for a valid artifact.** 0.56.0
  read the source first, under the 2 GiB source ceiling, so an invalid artifact with a missing or
  unreadable source got no report and exit 2, one whose source blocks on read got no answer, and a
  source between 256 MiB and 2 GiB was hashed and bound. Now an invalid artifact is reported, exit 1,
  without its source being read, and a valid one is refused with no report, exit 2, for a source that
  cannot be read or is over 256 MiB, Ethos's `max_file_bytes`. **New for library callers:**
  `grounding_check_reading_source` takes the source as a callback and calls it only for a valid
  artifact; `grounding_check` is unchanged. Checked against Ethos with a missing source, a sparse
  256 MiB + 1 source beginning `%PDF-`, and a FIFO held open and never written. A MINOR.

### Changed

- **`grounding-check` builds no `serde_json::Value` for an artifact that parses.** The tree its value
  checks walked was the peak, at 13.2–13.5× a valid input. Against 0.56.0, medians of five interleaved
  runs:

  | grounding artifact | peak RSS | wall |
  | --- | --- | --- |
  | nist-sp-800-171r3, 15.3 MiB | 205.9 → 62.2 MiB | 0.19 → 0.10 s |
  | nist-sp-800-37r2, 37.4 MiB | 492.5 → 142.8 MiB | 0.42 → 0.22 s |
  | nist-sp-800-161r1, 47.8 MiB | 639.4 → 194.3 MiB | 0.55 → 0.30 s |
  | nist-sp-800-53Ar5, 151.4 MiB, refused for 1.6 million spans | 1,922.8 → 153.9 MiB | 1.36 → 0.45 s |

  An artifact refused while scanning builds nothing either — 161r1 with junk after it, 540.3 →
  50.3 MiB — but one that scans cleanly and fails its typed parse still builds the tree, now Ethos's
  sorted and duplicate-checked one: 161r1 with an unknown key at its root peaks at 540 MiB, about 11×
  its input, as before, and takes 0.30 → 0.45 s. `docs/measurements/memory-ceiling/` §12 records
  these runs, made with `gcheckab.py`, and the `gcdiff.py` corpus behind the counts above. A PATCH on
  its own.

- **The oracle is Ethos v0.6.0, `8adda91`.** `ETHOS_ORACLE_REF` moved for the first time since it was
  set, from `5cb9f9b`, which predated grounding schema 1.1.0 and refused every page-less artifact this
  engine emits — `unknown_field` at `/elements/0/locator` — while the engine's checker accepted them.
  `oracle.rs` now checks all 16 committed Office documents, covering the eight page-less media types,
  page-less G2, and eight 1.1.0 rules broken one at a time; each fails against the old pin. Closes the
  page-less half of the "not covered" note on 0.56.0's G2 entry; the half about hand-built ids and
  overlapping cells stands. `ethos --version` prints 0.6.0 for both builds, so `ci/gate.sh` now also
  prints the commit `../ethos-oracle` is at. No output change; a PATCH on its own.

---

## [0.56.0] — the grounding schema's limits kept, and MCP safe to hand a path

**A MINOR, because an emitter changed.** `ground` used to exit 0 with an artifact the verifier refuses
for any document past one of `ethos.grounding.v1`'s limits other than the span cap; it now omits,
withholds or refuses, and says which (G2). The LangChain `ground` tool in both SDKs returns
`ethos-parser mcp`'s own summary, which had miscounted omissions since 0.49.0. Every artifact inside
the limits is byte-identical to 0.55.0's at equal version. `profile_sha256` is `sha256:73998…`, moved
by the version alone.

**And faster, and harder to break.** SHA-256 runs on the CPU's SHA-2 instructions on Apple silicon,
9–13% off `extract`, `ground`, `markdown` and MCP `node_get` as measured. MCP remembers which exact bytes already verified, so repeat calls on one
representation are 52–66% faster. A path a model names can no longer hang the server or exhaust its
memory, and an inline representation is no longer copied three times.

### Fixed

- **A path that is not a regular file no longer hangs MCP or exhausts memory.** The 2 GiB source
  ceiling was checked against metadata, which knows only a regular file's size, so `/dev/zero`, a
  pipe or a device was read without limit — the MCP server reached 2.8 GiB in three seconds and
  kept going. The read itself is now bounded one byte past the ceiling for `extract`, `markdown`,
  `html`, `ground`, `grounding-check` and MCP; `classify` and `overlay` read through
  `Document::open`, which has no ceiling, and are not covered here. CLI pipes and process
  substitution still work, and `ground` on the largest gate representation is unchanged
  (+0.7 MiB, byte-identical). In MCP, where a model names the path, a path that exists and is not a
  regular file is refused before it is opened — on Unix; Windows reports anything but a directory as a
  file: `/dev/stdin` read the server's own protocol stream and
  a FIFO with no writer blocked the open forever. **An inline `representation` is no longer copied
  three times**: the request is moved into the tool rather than cloned, and `ground` on an 82 MiB
  representation passed inline peaks at 1,413 MiB where it peaked at 4,867, with an identical reply
  (by path it is 276 MiB either way). Not done, deliberately: a cap on request line length — the host
  frames and holds every line, so any cap chosen here would be arbitrary. A MINOR on its own — MCP now
  refuses paths 0.55.0 read, and a source over 2 GiB with no size is refused where 0.55.0 read it;
  the section is already one for G2.

- **`ground` kept inside `ethos.grounding.v1`'s other limits, which it never looked at (G2).**
  0.55.0 enforced the span cap and nothing else, so a document past any other limit still exited 0
  with an artifact the verifier refuses whole. Every limit a record this engine wrote can reach is
  now kept, never by truncating. **An element whose text is over 16,384 bytes** — a paragraph of
  short runs joined past it, a spreadsheet cell of 32,767 characters — or a page-less element whose
  locator is over 2,048, which a crafted part or sheet name reaches, **is omitted** with its spans;
  in a PDF artifact later element ids close up behind it, and a page-less id is its node's and does
  not move. **More than 100,000 tables, any cell's text over 16,384 bytes, or a grid of more than a
  million cells withholds every table**, declared by `capabilities.tables: false` exactly as G1
  declares spans. **More than 5,000 pages, more than a million elements — counted after omission —
  or an artifact over 256 MiB including `ground`'s trailing newline is refused**: exit 2,
  `resource_limit`, no artifact, because the schema has no capability to declare a missing page and
  a partial set would be a silent hole. A producer string over the limit, which this engine never
  writes, is refused as malformed. What was omitted or withheld is declared on stderr with its
  counts, in MCP's `ground` summary, and to library callers in `Projection.elements_omitted` and
  `Projection.tables_withheld`; `OmissionReport` and `is_lossy()` are documented as the geometry
  ledger they always were. Comparisons are the checker's own — UTF-8 bytes, strictly greater — with
  the artifact ceiling one byte stricter for MCP and library callers, who get no newline. **Every
  artifact inside the limits is byte-identical**: `ci/artifact-bytes.py` equal over all 268, and the
  13 fixtures the schema-conformance test grounds are asserted to engage no degradation. Proven on
  tables this engine detected, re-sealed with a run and a cell past the limit: the engine's checker
  and the Ethos verifier both accept the degraded artifact, and both refuse it with the over-long
  text placed back in an element. The caps are one internal value, so tests exercise the element
  and page caps at their call sites, and the table, cell and grid caps in the function that decides
  them; fourteen wrong implementations were each shown to fail a
  test — among them `>=` for `>`, characters for bytes, a run's text measured instead of its
  block's, the element cap counted before omission, an id gap, an empty `tables` array for an absent
  one, one table withheld of several, and the newline left out of the artifact ceiling.
  **Unlike withheld spans or tables, an element omitted for its length leaves no trace in the artifact
  or the representation**: a pipeline that keeps only the artifact and discards stderr cannot tell.
  `docs/01-CONTRACT.md` §11 names the second omission reason — a length against a published limit,
  never a judgement of the text. New public items `ElementsOmitted`, `TablesWithheld`,
  `ELEMENTS_OMITTED_OVER_LIMIT`, `TABLES_WITHHELD_OVER_LIMIT`, frozen and documented. **Breaking for
  library callers:** `Projection` gains `elements_omitted` and `tables_withheld` and is not
  `#[non_exhaustive]`, so a struct literal or an exhaustive pattern stops compiling; `project()` newly
  returns `EngineError::ResourceLimit` for pages and elements, and the artifact ceiling is enforced by
  `to_canonical_bytes`, not by `project()`.
  **An emitter and exit-code change, so a MINOR** — although the only outputs that move are ones no
  verifier accepted. Closes the "not covered" note on 0.55.0's G1 entry. **Not covered:** a
  hand-built record can still carry an id past 256 bytes or overlapping cells, which no limit a real
  document meets reaches; page-less artifacts are checked against the engine's checker only, as the
  pinned Ethos predates schema 1.1.0. The SDK LangChain adapters' `ground` summaries are fixed below.

- **The LangChain `ground` tool's summary is `ethos-parser mcp`'s own, in both SDKs.** Since 0.49.0,
  when an element became a block, the Python and Node adapters reported nodes minus elements as
  "omitted for having none" — wrong on every document whose blocks merge runs: `irs-fw9` said 763
  where the engine omitted 127, `nist-sp-800-207` 87,472 where it omitted 8,095. They also lacked
  0.55.0's G1 clause and G2's two, and called an element omitted for its length one with no box.
  Their byte-for-byte pin never saw any of it, because both of its fixtures were single-run blocks
  with nothing omitted. The tool now makes one `tools/call` to `ethos-parser mcp` **by path, never
  inline** — the server holds an inline argument several times over — and returns that reply's text
  and `structuredContent`, so the words are MCP's by construction, including any clause added later.
  On a refusal it runs `ethos-parser ground` on the same path, so the error raised is `ground()`'s
  own. MCP's sentence is now built in one function, `ground_summary`, whose exhaustive destructure of
  `Projection` fails to compile when a field is added, and a unit test pins the full sentence with
  every clause firing — the first pin anywhere of G1's wording. New pins in both suites:
  `untagged-shredded-line` and `stroke-ruled-field-boxes` against MCP, re-sealed records past the
  string limit on `markdown-two-blocks` and `ruled-table-grid`, a reply carrying U+2028, the refusal
  raising `ground()`'s error, a shim proving one `mcp` run with a small request, and a scan that the
  adapters no longer format the sentence; five fail against the old adapters. Node's process
  machinery moved into a private `src/engine.js` so the tools can reuse it without a fourth export —
  with `run` taking optional stdin and `ground`'s temp-file handling extracted as
  `withRepresentationPath` — and three source scans were repointed at it: two would have passed
  vacuously on `index.js` alone, and the `maxBuffer` check, which had been matching a doc comment
  rather than the option, would have gone red. `ground()` in both SDKs now passes `--` before the
  path, so a path beginning with `-` is a path to the CLI as it is to MCP.
  `ci/sdk-suites.sh` now prints a failing Node suite's log instead of exiting before it. The ground
  tool's own failures change where they must: a timeout or a stdout ceiling names `mcp`, a refusal
  costs a second run, a path that is not valid Unicode fails as a JSON-RPC error in Node, and in
  Python a path whose filesystem bytes are not UTF-8 is refused by name rather than sent as a different
  file. The tool's output moves for the same input, which is a MINOR on its own; the section is
  already a MINOR for G2, and no version string moves in this change.

### Changed

- **SHA-256 uses the CPU's SHA-2 instructions on Apple silicon: `extract`, `ground`, `markdown` and
  MCP `node_get` are 9–13% faster.**
  `sha2` 0.10 enabled the ARMv8 backend only behind its `asm` feature, which this workspace never
  set, so every `aarch64` build hashed in portable code — and every `extract` hashes the payload to
  seal it and every read command hashes it again to verify it. `sha2` 0.11 detects the extension at
  run time. Interleaved on the largest gate document: `extract` 9.37 → 8.18 s (−12.7%), `ground`
  11.02 → 9.94 s (−9.8%), `markdown` −8.7%, MCP `node_get` about −11% per call; −9 to −13% on the
  smaller documents. Memory does not move. **Byte-identical** over all 268 artifacts, and an
  `x86_64` build under Rosetta 2 agrees with native. 0.11.0 was already in the dependency graph
  through `lopdf`, so this adds no crate and removes seven the old version needed. `docs/measurements/memory-ceiling/`
  §13, which also withdraws §12's statement that 0.10 used those instructions. A PATCH.

- **MCP stops re-verifying a representation it already verified: repeat `ground` and `node_get`
  calls are 52–66% faster.** Verification rebuilds and hashes the whole payload, and it was two-thirds
  of a `node_get` — 5.5 s of 8.3 on the largest gate document. The server now remembers the SHA-256
  of every path-form buffer that parsed and verified, and a call whose own bytes hash to one of them
  skips `verify_fingerprint` and nothing else: it still reads, parses and structurally checks its
  bytes and answers from them. Not the path, inode, size or mtime — a same-length rewrite with its
  mtime restored is verified again — and not the declared fingerprint. Inline input is verified every
  call. At most 64 digests, about 6 KiB; no document, tree, path or buffer is kept, and no argument or
  reply can name a digest. **Every reply is byte-identical to a fresh server's**, which a stdio test
  replays across a whole session against one-shot servers. Interleaved on 53Ar5: first sight of a file
  +2.3%, later `node_get` calls 12.78 → 4.86 s (−61.9%; −65% on the smaller
  documents), later `ground` calls −52.1%. **One pre-set line was breached, and it ships by the owner's decision:** back-to-back
  calls on the 950 MiB representation peak ~650 MiB higher (4823 vs 4174 MiB RSS), because each call now
  reads the next file before macOS has returned the previous call's freed tree — at 4 s between calls
  it is +290 MiB, at 8 s zero, and the smaller documents are unaffected. `docs/00-NORTH-STAR.md`
  decision 24 amends v1.2's *"not a session"*: no answer depends on an earlier call, only its cost.
  One bit leaks through latency — that these exact bytes were verified earlier in this process.
  Keeping the verified tree, for millisecond repeat calls, was refused. Eight wrong implementations —
  a length-only key, a prefix or head-and-tail hash, hashing before parsing, inserting before
  verifying, skipping whenever the ledger is non-empty, FIFO eviction, a ledger per line — each fail a
  test. `docs/measurements/memory-ceiling/` §14. A PATCH.

---

## [0.55.0] — the cut's horizontal half reaches the wire, and the first version released

**The first release.** Tagged `v0.55.0`, with `aarch64` and `x86_64` macOS binaries — each built,
executed on this host and compared byte for byte against the native build by
`ci/release-artifacts.sh` — and nothing on a registry. Linux and Windows are not shipped: nothing
here can execute them, and a binary nobody has run is an untested claim for an engine whose product
is byte-identical reruns. `profile_sha256` is `sha256:daada698…`.

**A MINOR, because readers and emitters changed.** Every PDF text run carries the `block` its page's
leading-gap cut placed it in, where the cut opened more than one; the ruled table rule accepts
either shape of grid evidence, stops reading inter-cell whitespace as rows, and stops reading a
stack of shaded lines as a grid; a grounding box's height is scaled by the rendered em rather than
the `Tf` operand; and `ground` withholds spans past `ethos.grounding.v1`'s cap instead of emitting
an artifact the verifier refuses.

**And the memory ceiling, byte-identically.** Four changes that move no emitted byte take the worst
gate document's peak from **6.49 GiB to 3.65**, every command that loads a representation from
about the payload's size less, and MCP `extract` on a 4.6 MB PDF from 8.7 GiB to 1.1.

### Added

- **`block` on `TextRunAttributes`** — which block of its page the leading-gap cut placed a run in,
  1-based in reading order. An **unnamed `Computed` index**, which is the only shape
  [`19-BLOCK-SUBDIVISION-SCOPE.md`](docs/19-BLOCK-SUBDIVISION-SCOPE.md) §6 permits without
  reversing P14: it says two runs are in different blocks and never that either is a paragraph.
  Absent wherever the rule declined, which — unlike `region` — is the ordinary case, because a page
  of uniform body text has no gap wide enough to open a second block and is supposed to have none.

  **Breaking in two ways a MINOR allows.** `TextRunAttributes` is not `#[non_exhaustive]`, so a
  downstream crate building one with a struct literal stops compiling. And it denies unknown
  fields, so a 0.54.0 reader — the library, its `ground`/`markdown`/`html`, or an SDK pinned to it —
  refuses a PDF representation from this build rather than ignoring `block`. Artifacts are already
  non-comparable across the version by `profile_sha256`; this makes them non-readable backwards too.

  The rule is a gap of at least **1.6 × the band's own modal leading**, in integers (`5·gap ≥
  8·leading`). Measured on the one gate document able to carry a real paragraph label:
  **63.7% of real paragraph breaks at 100% precision**, never firing mid-paragraph across 719
  chances. The third it misses is a ceiling rather than a shortfall — §9.2 measured that 35.1% of
  real breaks carry no extra leading for any gap rule to see. On `nist-sp-800-207` it produces a
  median of **9 blocks per page** and **0.12 blocks per line**, about eight lines to a block.

  `reading_order`'s existing `horizontal_cut` could not do this and its own doc says why: it cuts at
  *the widest gap and every gap tied with it*, and body text at uniform leading ties every baseline
  gap, so numbering its leaves would put one index on every line — *a line number wearing a block's
  name*. The criterion changed, not the machinery.

- **`READING_ORDER_RULE_V3`** — `gutter-columns-v3`, and **`TABLE_DETECTION_V4`**,
  **`TABLE_DETECTION_V5`** and **`TABLE_DETECTION_V6`** — the three ruled rule ids this release
  passed through, each kept as spelled because artifacts name it. Added to the public freeze and
  [`PUBLIC-API.md`](docs/PUBLIC-API.md).

- **`ci/release-artifacts.sh`** — builds and packages release binaries and labels each target in
  `SHA256SUMS.txt` **`verified`** (built, executed on the build host, every artifact digest over the
  gate corpus equal to the native build's) or **`compiled`** (built, never run). A target whose
  link step fails is reported rather than omitted. A script and not a workflow, because Actions
  cannot allocate a runner on this account and a `release.yml` would be a file that has never
  executed; a workflow can call it unchanged.

### Changed

- **`table_detection.ruled` `ruled-rects-v5` → `ruled-rects-v6`: `-v5` was wrong in both
  directions, and its benchmark could see only one.** Found while reviewing this release, before
  it was tagged.

  **It emitted stacks as grids.** The lattice is page-wide, so a column line can come from ink
  nowhere near the grid, and once empty bands are dropped a stack of full-width rectangles covers
  every face that remains. `nist-sp-800-207`'s disclaimer shades each line of one paragraph with its
  own rectangle and emitted as a **14 × 5 table whose thirteen cells each span all five columns** —
  its only interior column edges are the ends of a URL's 0.48pt underline. Every ruled table `-v5`
  emitted on the gate corpus was of that kind: that disclaimer on `207`, `218`, `161r1` and `53Ar5`,
  and two pairs of empty full-width bars on `171r3`. **Six fabricated tables in five of eight
  documents**, against a benchmark precision of 100%, because the benchmark's table documents are
  not NIST's. A grid must now be **divided inside itself on both axes**: some rectangle with an edge
  on an interior column line must span a kept row, and likewise for rows. That is the two-band floor
  asked of the ink instead of the band count, and like the floor it is no candidate rather than a
  refusal.

  **And it lost every grid drawn in rules.** A rule thinner than the lattice tolerance — pdfTeX
  draws `\hline` and `|` as exactly that — folds to one line and occupies no face, so selecting
  bands by faces kept none, and a grid `-v4` emitted by tracing produced **no table and no
  refusal**. On the benchmark that was a true 3 × 5 and a true 2 × 2. A rule now keeps the bands it
  crosses; a rectangle thick on both axes already occupied them, so no other page's selection moves.

  Measured with the new `docs/measurements/table-refusals/rule_ab.py`. Benchmark documents emitting a
  table go **12 → 14, every one holding a table in ground truth, zero false positives** — precision
  100%, recall 33%; ruled tables alone 10 → 12, `-v4`'s two back at `-v4`'s shapes. **On the gate
  corpus all six `-v5` tables are gone and none is added**, and over 41 further PDFs from the Ethos
  corpora it removes one more disclaimer and adds nothing. Every page `-v6` refuses is a page `-v4`
  refused. Compared byte for byte at equal profile, ten fixtures move: the six gate PDFs whose
  tables or refused pages change, and four — both IRS forms, `background-panel-not-a-grid` and
  `ruled-table-overlap` — whose tables and refused pages are identical and whose refusal only reads
  differently, below. No office fixture moves. **The refusal limitation also named `ruled-rects-v3`
  through both bumps of this rule** — the constant was spelled a second time in `limitations.rs` and
  nothing compared the two. It names the profile's rule now, and a test holds them together. Its
  explanation also said tracing *replaced* the face test, which it sits beside; it says so now. New
  public constant `TABLE_DETECTION_V6`.

- **`table_detection.ruled` `ruled-rects-v4` → `ruled-rects-v5`: the grid's own rows, not every
  band its edges imply.** `-v4` clustered every rectangle edge into lines and treated every band
  between them as a row or column. A table drawn as separated cell rows has whitespace between
  those rows, and that whitespace became a band nothing occupies — so the grid was larger than the
  page drew and the missing faces refused it.

  `01030000000045.pdf` paints **nine rectangles that are a complete 3 × 3 cell grid**. Its six y
  edges clustered into five bands, two of them inter-cell space: 5 × 3 = 15 faces with nine covered,
  which is the refusal's own arithmetic — *"9 rectangles implied 15 cells"*. **The rule declined a
  perfectly drawn grid over two rows it had invented.** It now emits `3 rows, 3 columns, 9 cells`.

  **A band no rectangle occupies is not a row.** Bands are selected before anything is asked of the
  grid, and both acceptance paths then speak of the rows and columns that exist — tracing
  especially, because a page must not be required to draw gaps it deliberately left.

  **And a grid needs two bands on both axes**, which is the face floor's own argument carried one
  step: two faces in a line is two boxes. Selection makes that shape reachable, since a page of
  framed form fields collapses to an N × 1. Without the floor the benchmark emits **17 documents
  with four false positives, every one single column**; with it, **12 with none**. It costs one true
  1 × 3, a lone header row geometry cannot tell from three boxes in a row. **So a single-row or
  single-column ruled grid 0.54.0 emitted is now no candidate at all** — no table, and no
  `ruled-table-candidate-refused` naming it, on the floor's own judgement that a stack of boxes is an
  ordinary page. On pages still refused, the detail's cell count is the kept grid's.

  Documents emitting a table go **7 → 12, all twelve with a table in ground truth, zero false
  positives** — precision 100%, recall 29%. **Zero false positives on the benchmark only:** on the
  gate corpus this rule emitted six tables and all six were fabricated — see `-v6` above, which
  removes them. Across this entry's two ruled changes: **5 → 12 documents, 2.4× the recall,
  fabrication at zero on the benchmark throughout.**
  `background-panel-not-a-grid` refuses at every step.

- **`table_detection.ruled` `ruled-rects-v3` → `ruled-rects-v4`: the ruled rule takes either of
  two shapes of evidence.** `-v3` had one precondition — every implied face covered by a rectangle
  that is not the enclosing border. That is right for a producer drawing cells and wrong for one
  drawing rules. Over `opendataloader-bench`, of the 42 documents whose ground truth holds a table,
  **all 30 that draw rectangles implying a grid were refused by that clause alone**, at a median
  57% of faces drawn: a page laying down row separators and no column separators has stated
  exactly where its grid lies while drawing almost none of its cells.

  `-v4` keeps that test and adds **line tracing** — every row and column boundary carried end to
  end by the rectangle edges lying on it, gaps closed by collinear ink only, merged rather than
  summed. **Either suffices.** Neither subsumes the other, which is why this is a widening and not
  a swap: a merged cell breaks an interior line, so tracing refuses what faces accept, and a
  rules-only grid draws no cell, so faces refuse what tracing accepts. Requiring both would keep
  all 30 refused. **Nothing `-v3` emitted is lost** by `-v4` — though the release as a whole gives up
  single-row and single-column grids, on purpose, at `-v5`'s two-band floor above.

  Documents emitting a table go **5 → 7**, all 7 with a table in ground truth, **zero false
  positives**. Tracing cannot fabricate: the lattice is built from rectangle edges, so a line
  nothing drew is not a lattice line. The enclosing rectangle counts toward the four outer lines,
  which it draws by definition, and helps no interior line —
  `background-panel-not-a-grid` still refuses under both paths. **The refusal reads differently on
  every page it names**: the kind `a cell the ink does not draw` becomes `a grid line the ink does
  not trace`, and each page's detail names the first line its ink does not carry.

  The gain was small, and the first diagnosis for it — one page-wide lattice traced across logos
  and borders — was wrong: T4 found the refused pages draw complete grids whose rows have whitespace
  between them, which `-v5` above addresses. Clustering rectangles into candidate grids is not the
  next change.

- **`reading_order_rule` `gutter-columns-v2` → `gutter-columns-v3`** on the PDF profile, so
  `profile_sha256` moves and every golden regenerates. A bump rather than a new name on
  `READING_ORDER_RULE_V2`'s own test: the rule reads the same evidence — whitespace in page space —
  and reports more of what it found. **One id and not two**, on that same doc's *"two ids for one
  rule would claim a precision that does not exist"*: one cut emits the order, the regions and the
  blocks, and none can move without the others. `-v2` keeps its spelling; artifacts exist under it
  and it promises a region and no block. **The nine office profiles are untouched.**

- **The unruled table rule tests its lattice-size cap before its gutter floor.** More than one
  precondition fails on a typical page and only the first is reported, so the order decides what a
  consumer is told. `MAX_FACES` is 4 096 and the median candidate is 4 628 faces on a page of prose
  and 6 672 on one holding a table, yet `LatticeTooLarge` fired **zero** times across 200
  opendataloader-bench documents because the gutter check always answered first with a few hundred
  centipoints of word spacing. Both were true; the word gap read as a near miss on a page whose
  candidate was a histogram of where words start. The reported refusal moves to
  `lattice_too_large` on **117** of 199 documents measured in isolation. The split moves again with
  every ruled change, because `unruled::detect` runs only on the runs no accepted ruled table
  already claims: on the tree this release ships it is **115 `lattice_too_large`, 81
  `gutter_below_floor` and 3 `faces_without_text`**. **No table changed at that commit** — 115
  tables across the eight gate documents, byte-identical — but the refusal is inside the artifact,
  so `extract`, `markdown` and `html` moved on every gate PDF, with their
  `representation_c14n_sha256`, while `table_detection.unruled` stayed `unruled-align-v1`: a rule
  id that reports a different first refusal for the same page.

- **The tagged role path is shared instead of cloned once per run and again per node.** Peak
  resident memory on the 733-page gate document falls from **6647.0 MiB to 4663.7 — 29.8%** — and
  the artifact is byte-identical, verified both by the goldens and by hashing both arms of an
  interleaved A/B across three repetitions. `bind_structure` deep-cloned the whole
  `PdfTaggedLocator` into every run and `to_representation` cloned it again into every node: ~21.9M
  `Vec<String>` elements per copy, held twice at peak, for **thirty distinct role paths over
  twenty-three distinct role names**, the dominant one 15 deep and carried by 1.2M runs. The tree's
  bindings hold `Arc<PdfTaggedLocator>` now, so 5,661 locators exist instead of 1.65M clones. The
  clone sites are unchanged — they were already `found.clone()` and are pointer clones now.
  −22.0% at `--max-pages 128`, −16.1% / −14.9% / −14.6% on the three mid-sized documents, −6.9% on
  a six-page form. Wall time falls 2.6–8.6% (interleaved, median of five), largest on the densest
  document; a 36% fall two sequential runs showed was machine state, and is not claimed.

  **`StructuralLocator::PdfTagged` now carries an `Arc`**, which is source-breaking for a
  downstream crate matching that variant. Thirteen in-tree sites are updated. By
  [`RELEASING.md`](docs/RELEASING.md) §4 the rule is output-based and byte-identical means PATCH, as
  0.37.1's "the run buffers move instead of cloning" was — but that rule measures bytes and says
  nothing about compilation. It ships inside 0.55.0, a MINOR on other grounds, so this version did
  not have to settle that; a PATCH that changed a public type's shape would.

- **MCP stopped parsing every artifact back into a tree.** `tool_extract` handed the canonical
  bytes to `serde_json::from_slice` so they could sit in a `json!` response, then serialized the
  response back into one String — the artifact three times over, the middle copy a value tree
  several times the text. A 4.6 MB PDF peaked at **8.7 GiB** over MCP against 1.4 GiB on the CLI,
  on the surface `mcp.rs` calls the one that matters most. It now peaks at **1.1 GiB (−87%)**, and
  MCP runs at about the CLI's own peak across the gate corpus. The 733-page document, never run
  through the old route because it would have needed ~30 GB, needs 3.7 GiB. **Byte-identical in the
  build that ships**: an artifact reply writes every key in sorted order around the canonical bytes,
  which is what a release build's `serde_json` printed — verified over 84 MCP sessions across
  `extract`, `ground` and `node_get`, and on the headline document, with zero differing bytes.
  **The envelope is now canonical in every build, which it was not:** core's dev-dependency
  `preserve_order` unifies into `cargo test --workspace`, so the old envelope was insertion-ordered
  in the gate's test build and sorted in release. The first version of this fix failed the gate on
  exactly that. `node_get` returns one node and keeps its `Value`.

- **A canonical object's largest field is adopted into the output instead of copied into it.**
  c14n sorts keys by staging every field in its own buffer and then copying each into the output,
  so the representation payload's `nodes` — 805 MiB on the largest gate document, 99.9% of the
  payload — existed twice during `seal`, which is where that document peaks. At the top level
  nothing has been written yet, so `CanonicalMap::finish` now builds the result around that buffer:
  shift it right in place, write the prefix into the gap, append the suffix. Peak RSS on
  `nist-sp-800-53Ar5` **4664.8 → 3717.0 MiB (−20%)**, footprint −910.9; −19% on `161r1`, −16% on
  `171r3`; byte-identical across 86 documents and every canonical subcommand; wall time within 2%. The worst gate document now peaks at 3.65 GiB, down
  from 6.49 GiB when this work began. **Reserving the output at its final size — the change first
  proposed — was measured beside it and bought nothing on any axis, and is not shipped.**

- **A representation's fingerprint is hashed as a stream.** `verify_fingerprint` rebuilt the
  payload's canonical bytes in full to hash them and threw them away — 805 MiB on the largest gate
  document — about the payload's size in memory for every command that loads a representation:
  `ground`, `markdown`, `html`, and MCP's `ground` and `node_get`. The payload now writes its eight
  members in the order c14n sorts them, serializing each value — each node, one at a time —
  straight into a sink that hashes 64 KiB at a time. A generic streaming sink would not have helped:
  c14n sorts an object's keys by staging every field, so `nodes` was materialized before a byte could
  reach a hasher. Measured against the build before it, interleaved, output byte-identical: `ground`
  on the largest document **4093 → 3299 MiB (−19%)**, `markdown` −766 MiB, `ground` −226 MiB on
  `161r1` and −70 MiB on `171r3`, with wall time within noise (−1.3% to +1.4%). It took three
  attempts: streaming each node through a scratch buffer saved the same memory but cost 4–7% of wall
  clock; hashing in 64 KiB blocks on its own changed nothing; serializing straight into the sink
  removed the copy and the cost with it. **It does not make verification faster** — the walk over
  every node is still most of a load's wall clock, and only hashing the input's own bytes would
  remove that. **Byte-identical by construction and by proof:** `seal` still hashes the materialized
  bytes it keeps for the emit path, so the two routes must agree or every sealed artifact would fail
  its own verification, and a test states it outright. A PATCH: no emitted byte moves.

- **The PDF reader keeps each glyph's advance instead of summing them away.**
  `ShownText::code_advances` holds the per-code deltas `show_text` used to add into one total and
  discard, which is what a sub-run extent — a word box — has to be built from. Aligned with the
  codes, not the characters, because a code may decode to more than one; `scalar_code_mismatch`
  flags exactly that, and fires zero times over the four gate fixtures' 155 000 nodes, so anything
  indexing these by character cannot prove it is wrong on this corpus. Crate-internal and on no
  wire: a `debug_assert` where the run is consumed checks one entry per code and that the entries
  account for the total. `ci/artifact-bytes.py --small` is byte-identical over 236 artifacts.

### Fixed

- **The ink box was scaled by the raw `Tf` operand rather than the rendered em.** On a page that
  carries its type size in the text matrix, every grounding box came out about a point tall — all
  **82 909** of them on `nist-sp-800-207`, whose body text is 13.3pt. The *width* was already
  carried through the CTM, so the two axes of one rectangle were in different spaces, which is why
  adding only the text matrix would still have been wrong. Scaling is now by the vertical component
  of the text rendering matrix (§9.4.4), so a size carried in the text matrix or the CTM measures
  as one carried in the operand does. No test caught this: geometry sits outside
  `representation_c14n_sha256`, and the one height test exercises only the operand-carried path.

  On that document the 82 909 measured run boxes go from 110–123 centipoints tall to **665–3 103,
  median 1 329**, none at or below 2pt. Every measured box in `extract`, and every `ground` span
  and element box built from one, moves — **while `representation_c14n_sha256` does not**, so a
  consumer comparing that fingerprint will not see this change; `profile_sha256` is the one that
  moves. The wire `font_size` still carries the raw `Tf` operand, deliberately.

- **Three files claimed 0.50.0 against a 0.54.0 tree** — `README.md`, `docs/README.md` and
  `docs/CAPABILITY.md`, the last of which opens with a rule requiring it to move with the version.
  `ci/doc-version.sh` now checks every stated version against the workspace in both `ci/gate.sh`
  and CI — those three and `packages/node/package.json`, which cannot move alone (its vendor digests
  and docushell's pin move with it). A claim whose pattern stops matching fails as a blind check
  instead of passing. `packages/python/pyproject.toml` is exempt: its version is dynamic.

- **`ground` emitted an artifact the Ethos verifier refused for large documents.**
  `ethos.grounding.v1` caps `spans` at a million, and the projection never looked: the 733-page gate
  document produced 1,619,510 spans, the engine's own `grounding-check` called the artifact
  `invalid` and `ethos grounding check` refused it (`limit_exceeded` at `/`), while `ground` exited
  0. Past the cap the projection now keeps every element and withholds the spans — all of them,
  never truncated to the cap, since a partial set would ground some runs and silently drop the
  rest — and declares it three ways: `capabilities.spans: false` in the artifact, a stderr note
  naming `spans-withheld-over-schema-limit`, and MCP's `ground` summary; library callers read
  `Projection.spans_withheld`. Verified with release builds: on the 733-page document
  both checkers now accept the artifact — the engine's `grounding-check` and `ethos grounding
  check` each exit 0, where they returned 1 and 2 — and it carries its 50,329 elements, no spans,
  and shrinks from 151.4 MiB to 6.6 MiB; `ground` on the three next-largest gate documents is
  byte-identical to before. Every artifact under the cap is byte-identical, because the
  rule only engages past it. **An emitter change, so a MINOR** — although the only outputs that move
  are ones no verifier accepted. New public items `SpansWithheld` and `SPANS_WITHHELD_OVER_LIMIT`,
  frozen and documented. The end-to-end test grounds the 733-page document through both checkers
  and is `#[ignore]`d, because through the debug binary it would add minutes to every gate run; the
  rule itself is tested in the grounding crate with a small cap. **Not covered:** the schema's
  other limits — 5,000 pages, a million elements, 100,000 tables, 16 KiB strings — are still not
  enforced by the projection. Nothing in the corpus comes near them.

### Measurements

- **`docs/measurements/cross-architecture/`** — output does not depend on the instruction set.
  An `x86_64-apple-darwin` build from the pinned 1.88.0, executed under Rosetta 2, matches native
  `aarch64-apple-darwin` on **412 comparisons over 86 documents with zero mismatches**: `extract`
  and `classify` from a PDF, `markdown`, `html` and `ground` from a representation, and 22 refusals
  compared by their stderr. It is the axis integer centipoints exist to settle, and it had never
  been tested. The operating-system axis has not been: Linux and Windows remain unbuilt and
  unexecuted. The instrument's first run was an overclaim — 344 comparisons, 194 of them `markdown`
  and `html` refusing a PDF they were handed — and was corrected before this figure.

- **A private corpus's measurement** — "684 of the 981 pages carry a text layer, the other 237
  score 1.0" did not reconcile: 684 + 237 is 921, the pages the harness scores, not the corpus. Three
  populations were sharing one denominator — 981 in the corpus, 921 scored, 756 carrying text
  objects — and each is now named where it is used.

- **`docs/measurements/table-refusals/`** — six studies of why this engine finds so few tables,
  which drove the three ruled changes above.

  **T1–T1b, against 0.54.0:** the engine emitted a table on 5 of the 42 benchmark documents that
  hold one, all five from the ruled rule; the unruled rule refused on 199 of 200, every refusal
  `gutter_below_floor`. Table and prose pages share a 416-centipoint median gutter only because
  `gutter_fault` reports the leftmost sub-floor gap, which on any prose page is word spacing — so
  `COLUMN_GUTTER_MIN` is not the lever. Crossed with ground truth, no lattice metric separates a
  table page from a prose page, and three of five are inverted.

  **T2:** scoping the unruled candidate to a block, as T1b predicted, shrinks the lattice 30–40× and
  still emits nothing — zero candidates would emit at either scope. The fold tolerance and the
  gutter floor contradict each other, and occupancy sits at a median 54% on table and prose blocks
  alike. **T3:** a perfect unruled rule could address at most 12 of the 42, at a measured ceiling of
  17% precision, since prose blocks outnumber table blocks 10.6 to 1; 30 of the 42 draw rectangles
  the ruled rule refused on one clause, so the rework went there. **T4:** those refusals were not a
  page-wide lattice crossing logos, as `-v4` first diagnosed, but whitespace rows the lattice
  invented. **T5** is `-v5`; **T6** is `-v6`, and adds `rule_ab.py`.

- **`docs/measurements/block-subdivision/probe3b.py`** — the instrument behind
  [`19`](docs/19-BLOCK-SUBDIVISION-SCOPE.md) §11.2's numbers, which had never been committed. Its
  headline reproduces eight releases later (63.7% against 63.0%), and 1.15×'s published 1.1%
  false-fire has gone to zero, so the margin that chose 1.60× is now zero. §11.4 forbids acting on a
  one-document result, so 1.60× ships — but a second labellable document would now decide a live
  question.

- **`docs/measurements/memory-ceiling/`** — this file's own memory figure was wrong, and is
  withdrawn. `ci/bench.py` shipped "peak RSS runs roughly **300x** the input"; measured over the
  eight gate documents it runs **143x to 933x**, a 6.5x spread, and on the engine that ships 135x
  to 524x. It is a corpus median and never was a bound. "~4.7 MiB per page" was also a median — the
  real range was 3.20 to 9.07, now 3.01 to 6.58.

  Three things nobody had measured. The corpus's worst case had only ever been extrapolated: it is
  **6.5 GiB for a 7.12 MiB input**, now 3.65. Peak is **linear in admitted pages within one
  document**, so there is no superlinear retention — the cross-document spread is content density.
  And **`--max-pages` leaves a floor it cannot lower**: `--max-pages 0` costs 222 MiB on the
  733-page document, because `structure::read` and `tree_mcids_by_page` are built above the
  `let budget`. So the two ceilings in the tree do not compose into a memory bound — nothing maps a
  permitted 2 GiB input onto a peak figure, and a caller who needs a hard memory ceiling still does
  not have one. `extract --help` gives a sizing rule instead of a ratio: about 7 MiB per admitted
  page plus 0.35 MiB per page in the document, which over-predicts the worst gate document by 44% —
  loose, in the safe direction.

  Four proposals died with a measurement rather than an argument, recorded so the slice is not
  spent twice: streaming the artifact buffer (950 MiB at an instant that sits 1.1–2.1 GiB below the
  high-water mark), mimalloc (**+22%**), bounding rayon's threads (~97 MiB, +47–54% wall clock),
  and narrowing the page fold, which is v2-S15's refusal in disguise.

- **Freeing memory sooner was measured and refused: it raised the peak.** An audit claimed that
  dropping the lopdf object graph before `to_representation` saved 838 MiB; its refuter put the
  whole graph at 149 MiB. Rebuilt and measured against today's engine, interleaved, five runs per
  arm, every artifact byte-identical: it **raises** peak RSS by 343 MiB and peak *footprint* by
  **668 MiB** on `nist-sp-800-53Ar5`, and by 211 / 241 MiB on `nist-sp-800-37r2`. Dropping the
  whole extract page graph before `seal` as well adds nothing. Footprint rising more than RSS rules
  out reclaimable pages: the change genuinely raises what macOS charges the process. The auditor's
  −838 MiB was a real measurement of the engine before role-path sharing; the sign flipped with an
  unrelated commit, which is the reason to refuse it rather than re-tune it. The lesson recorded in
  `docs/measurements/memory-ceiling/` §9: in this engine, memory is released by not allocating,
  not by freeing sooner. Baseline footprint also runs 13–22% below RSS, so the RSS-based sizing
  rule over-provisions on macOS — the safe direction.

- **The read side had never been measured, and verification is most of it.** `ground`, `markdown`,
  `html` and MCP's `ground` and `node_get` load a representation and verify its fingerprint by
  rebuilding the whole canonical payload. On the largest gate document `ground` peaks at 4.17 GiB —
  **531 MiB above `extract` producing the same artifact** — and measurement-only arms, never
  shipped, show verification accounts for about the payload's size in memory (805 MiB there) and
  **55–64% of the wall time on every read command at every size**: `ground` on that document runs
  18.4 s with it and 8.3 s without. Freeing the source buffer early does nothing. A streaming hash
  would not help, because c14n stages `nodes` in full to sort keys; hashing the input's own bytes
  would, but is not verdict-identical — about 25 fields parse an explicit empty value the same as
  its absence — so the fix is left as an owner's choice among three options. *The memory half has
  since shipped — "A representation's fingerprint is hashed as a stream", under Changed, found a
  route around the staging this sentence describes: `ground` on the largest document now peaks at
  3299 MiB, below `extract`'s 3717, so the 531 MiB headline no longer holds. The wall-time half has
  not.* `docs/measurements/memory-ceiling/` §12. `grounding-check` peaks at 12.7–13.5x its input,
  the worst ratio in the engine, from parsing its artifact twice. **Found on the way, and fixed in
  this release** (see Fixed): `ground` emits a grounding artifact the Ethos verifier refuses for the
  largest gate document — 1,619,510 spans against `ethos.grounding.v1`'s 1,000,000 cap, which the
  projection does not enforce — so grounding fails silently for documents past roughly 450–750 pages
  while `ground` exits 0. Confirmed by the engine's own check, an exact count, and `ethos grounding
  check`.

---

## [0.54.0] — a word gap the page opened by moving the cursor

**A PDF may open a word gap without drawing a space glyph** — it moves the text cursor with a `TJ`
adjustment instead. `content.rs` already recognises that, writes the space into the run's own text
and flags it `synthesized` so nothing mistakes it for a character the document contains.

**The block rule then measured the same gap a second time** — against `INK_EPSILON_CENTIPOINTS`,
a 12-centipoint *quantization* epsilon — decided it was a break, and started a new block. So a
page whose word spaces are cursor moves emitted **one word per block**:

```
coordination          coordination geomet
geomet          →     ry with a N
ry
with
a
```

**Measured over 981 documents of a private corpus**, before and after, per document:

| | 0.53.0 | 0.54.0 |
| --- | ---: | ---: |
| documents whose block count changed | — | **296 of 735 (40%)** |
| documents made **worse** | — | **0** |
| total blocks | 463 715 | **405 052** (−12.7%) |
| median characters per block | 5.42 | **8.40** |

The largest single change is 1 774 → 356 blocks, 5.3 → 30.4 characters each.

**It introduces no threshold, and that is the point.** A gap epsilon sized to word spaces was
measured and refused at 0.47.0 — *"Latin has a trough to site it in and CJK has none, so it would
be a measurement on one script and a tuned knob on the other."* That was re-measured here over
**749 409 same-baseline pairs**: for Latin pairs carrying a synthesized space the distribution
decays monotonically from its word-space mode at 0.6–0.7 pitch, and the shallowest band is 419 per
unit against 929 below and 494 above — a factor of 1.2, not the empty valley `INK_EPSILON`'s own
justification rests on. **There is no trough to site a ceiling in, so this rule has no ceiling.**

What stands in for one is that **the space is already in the run's text either way**. Joining moves
a block boundary; it changes no byte of text. And the *declared* path has always joined on exactly
this test — `drew_space`, with no gap check at all — because an mcid group is the document's own
statement that two runs belong together. This is that clause reaching the undeclared path, where
the reader's own insertion is the only statement available.

**No golden changed, for the second release running.** `SynthesisReason::TjGap` fires zero times on
four of the five gate documents, so the fixtures cannot see this rule at all.
`a_cursor_moved_word_gap_does_not_break_the_line` now holds it, verified by reverting the change
and watching it **fail**.

**What this does not fix.** Intra-word splits survive where a run's advance exceeds even the
widened `ink_reach` cap — `geomet` / `ry` in the sample above, where the advance runs 17% over the
font median. And CJK is untouched by construction: it draws no word spaces, so no space is
synthesized and no join is offered. The 0.47.0 refusal stands there in full.

`markdown_rule` moves `markdown-blocks-v6` → `-v7` and `html_rule` `html-blocks-v6` → `-v7`,
together, because the change is in `ink_sequenced`, which both projections and `geometric_blocks`
call.

---

## [0.53.0] — a median used as a hard bound split words in half

**Found by scoring a private corpus for the first time.** An English chemistry page scored a
flat **1.0** on text edit distance, and the output explained why: `coordination` came out as
`coordi` and `nation`, `There` as `T` and `here`, `Figure` as `F` and `igure`. Not a decoding
failure — a join failure, mid-word.

**The cause.** [`ink_reach`](crates/ethos-parser-core/src/markdown.rs) capped a run's reach at
`glyphs × reference`, where `reference` is the font's **median** advance per glyph. A median is a
central estimate, so **half of all runs exceed it by construction** — and the join epsilon is 12
centipoints, so a fraction of one percent over the median is enough to manufacture a gap that is
not there.

Measured on that page:

| | |
| --- | ---: |
| `coordi` advance | 2 509 over 6 glyphs (418/glyph) |
| font median | 415/glyph |
| old cap | 6 × 415 = **2 488** — 21 centipoints short of the true advance |
| true gap to `nation` | **8** centipoints |
| gap after truncation | **29** — over the 12-centipoint epsilon |

**The fix is one token.** The cap is now `(glyphs + 1) × reference`: the same **one glyph of
slack** that `ink_sequenced` already allows on the overlap side. The bound was one-sided — a run
could overlap the next by a whole glyph and yet was refused a single centipoint of reach beyond a
median. No constant is introduced and the multiplier stays 1, which is what
[`ink_reach`'s own doc comment](crates/ethos-parser-core/src/markdown.rs) requires of it.

The `AC` cell-pitch run that the cap exists to refuse — advance 12 053 over 2 glyphs against a
median of 330, **eighteen times over** — is nowhere near the widened bound and is still refused.

**Corpus effect**, over 981 documents of a private corpus:

| | 0.52.0 | 0.53.0 |
| --- | ---: | ---: |
| median characters per block | 3.0 | **4.0** |
| median share of blocks ≤2 chars | 41% | **31%** |
| documents >50% tiny blocks | 306 | **253** |

Nothing else moves: groundability, artifact count, limitation codes and hard failures are all
identical.

**No golden changed, and that is the finding underneath the finding.** The engine corpus never
exercised a run whose advance sits just above the font median, so the whole test suite was blind to
this. A regression test now holds it — `a_run_wider_than_the_median_glyph_still_joins`, verified to
**fail against the old cap** rather than merely pass against the new one.

**What this does NOT fix.** Words are still separate blocks where the page drew a space between
them: the gap there is ~300 centipoints against a 12-centipoint epsilon, and bridging it is the
pitch-relative epsilon that 0.47.0 measured and declined — *"Latin has a trough to site it in and
CJK has none."* That refusal stands. The page above is materially better and still fragmented.

`markdown_rule` moves `markdown-blocks-v5` → `-v6` and `html_rule` `html-blocks-v5` → `-v6`,
together, because the change is in the function both projections call. Block-level grounding
elements move with them, since `geometric_blocks` is the same code.

---

## [0.52.0] — a table refused by hand and derived instead

**A reader changed.** 0.51.0 named its own limit: a width was found by asking the font's own
decoder what a code means, so coverage stopped at the ASCII range `StandardEncoding` carries. That
entry, and decision #22's row, both said widening it *"needs the Annex D glyph-name column, which
is its own measurement rather than a guess bolted on"*.

**The measurement was made, and it refused the obvious version.**
[`docs/21`](docs/21-STANDARD-14-ASCII-COVERAGE-SCOPE.md) classified all 1 238 remaining absences by
resolving each node's `font_id` back to the `/BaseFont` its document declares:

| Class | Nodes | Share |
| --- | ---: | ---: |
| the font is **not** one of the standard 14 | 1 110 | 89.7% |
| not a text node | 77 | 6.2% |
| Core-14, every code ASCII | 44 | 3.6% |
| **Core-14 + a code `WinAnsiEncoding` defines** | **7** | **0.6%** |

**Seven nodes.** 96–224 entries of hand-transcribed specification data for 0.03% is the trade this
repository refuses elsewhere — `deny.toml`'s header makes the same argument about the same kind of
table, and `docs/20` §4 rejected pdf.js's metrics partly for carrying two verified `xHeight`
transcription defects.

**So the table is derived, not transcribed.**
[`vendor/generate-winansi-glyph-names.py`](vendor/generate-winansi-glyph-names.py) emits an entry
only where three independent sources agree: this repository's own `WIN_ANSI` code-to-text column,
Adobe's Glyph List — passed in by path and **not vendored**, because it is a tool used once rather
than data the build reads — and the glyph repertoire of `vendor/afm/`, which disambiguates the
AGL's several names for one codepoint and proves the chosen name is a real Adobe glyph rather than
a plausible-looking typo. A name whose AGL codepoint disagrees with `WIN_ANSI` is a hard failure,
because two vendored tables disagreeing is a reason to stop rather than to pick a winner.

**Two codes are refused by the generator: `0xA0` and `0xAD`.** Annex D notes that
`WinAnsiEncoding` also encodes `space` at `0xA0` and `hyphen` at `0xAD`, while `WIN_ANSI` decodes
them to U+00A0 and U+00AD, which is right for *text* and leaves no AFM glyph at that codepoint.
Both readings are real and they disagree, so neither is emitted — a width from the wrong reading is
a plausible number for a glyph the document did not ask for. **216 of 218** populated codes carry a
name.

**The guarantee is re-checked in-repo with no external source.** Two tests assert that every name
in the table is a glyph some vendored AFM carries — `eacutte` for `eacute` fails — and that the
table is populated at exactly the codes `WIN_ANSI` is, minus those two.

**It recovered exactly the seven nodes predicted.** Over the same 37 documents, measured ink boxes
move **23 885 → 23 892 of 25 123** and typed-absent **1 238 → 1 231**; the "Core-14 and a code
`WinAnsiEncoding` defines" class is now zero. Prediction and outcome agree to the node.

Seven is a property of *this* corpus — English scientific PDFs in unembedded Times and Helvetica.
The table is general: a population writing Latin-1 accented text in standard-14 faces gets far
more, and gets it without another decision.

**Profile.** `font_metrics_data_version` moves `core14-afm-1` → `core14-afm-2`, because it names
the metric data **and the join used to reach it** — the AFM bytes are unchanged and the route to
them is not. `cmap_data_version` deliberately does **not** move beside it: this table turns a code
into a width, never into different text, and a field that moved for both would stop telling the two
apart.

---

## [0.51.0] — the metrics §9.6.2.2 expects a reader to hold

**A reader changed, and it is the largest groundability move since 0.46.0.** A PDF may name
`/BaseFont /Helvetica` with no `/Widths` and no `/FontDescriptor`. The specification permits that
**because** a conforming reader is expected to hold the standard-14 metrics — so they are known and
merely absent from the file, which is the standing `fonts.rs` already gave an omitted `/DW`:
*"Reading a normative default is reading the document, not guessing at it."* This build holds them.

Adobe's 14 AFM files are vendored **pristine** in `vendor/afm/`, with `MustRead.html` beside them,
and embedded verbatim by `include_str!`. Decision **#22** of `docs/00-NORTH-STAR.md` is where the
licence was accepted; `docs/20-STANDARD-14-METRICS-SCOPE.md` is the measurement behind it.

**Measured before and after on the same 37 documents of a private corpus**, with the same instrument —
every document declaring a Core-14 face with no `/Widths` and no `/FontDescriptor`:

| | 0.50.0 | 0.51.0 |
| --- | ---: | ---: |
| geometry entries | 25 123 | 25 123 |
| measured | 12 937 (51.5%) | **23 885 (95.1%)** |
| typed-absent | 12 186 (48.5%) | **1 238 (4.9%)** |
| documents declaring `font-widths-absent` | 66 | **0** |

**10 948 of 12 186 absent ink boxes recover — 89.8%.** A node with no ink box is omitted from
`ethos.grounding.v1` entirely, so those are runs that had text and could not be quoted and now can.
The geometry-entry count is **identical on both sides**: no text is gained or lost, and no node
appears or disappears. Only whether each one can be cited.

The spike in `docs/20` predicted 83.4% over 36 documents. It is not the same denominator — that
count was ungroundable *nodes* over a set found by the limitation code, this one is geometry
entries over a set found by scanning font dictionaries — so the two are close rather than
comparable, and the shipped number is the one measured on the shipped code.

**Verified against Adobe's published numbers by hand**, not merely for presence: the conformance
fixture `synthetic/simple-text` draws `Hello Ethos` in 24pt Helvetica, whose AFM widths sum to
5113/1000 em. 5113 ÷ 1000 × 24 × 100 = **12 271 centipoints**, which is exactly the advance the
engine now reports.

**What did not change, and is refused on purpose.** Supplying Helvetica's metrics for a font the
document calls `Arial` is a metric *substitution*, not a reading, and `afm::for_base_font` matches
the Core-14 names exactly and nothing else. The residual 1 238 absences are that refusal working,
plus codes outside this profile's encoding tables: a width is found by asking the font's own
decoder what a code means, so coverage stops at the ASCII range `StandardEncoding` carries. Widening
it needs the Annex D glyph-name column, which is its own measurement rather than a guess bolted on —
now made, and **refused**: it would reach **7 of those 1 238 nodes**. See
[`docs/21-STANDARD-14-ASCII-COVERAGE-SCOPE.md`](docs/21-STANDARD-14-ASCII-COVERAGE-SCOPE.md).

**The licence is the real cost, and it is not OSI-approved.** APAFML requires that `MustRead.html`
travel with the files under that exact filename, that per-file copyright lines survive, that any
modification be prominently noted in the modified file — and, a fourth obligation the scope
document's quotation had truncated, **that the licence paragraph itself not be modified**. So
`MustRead.html` is vendored byte-exact, original classic-Mac CR line endings included. Nothing in
`vendor/afm/` is modified, so nothing there carries a modification note.

`APAFML` is **deliberately absent from `deny.toml`**. That allowlist governs crate licences in the
resolved dependency graph; these are data files and never enter it, exactly as `deny.toml` already
records for Adobe's CMap data. An entry `cargo deny` could never match is the "just in case" entry
that file's own header forbids. Stated rather than hidden: **a non-OSI-approved licence is present
and CI is green, because no tool here can check it.** The review is decision #22, `NOTICE`, and
`vendor/afm/README.md`.

**Provenance.** No copy of Adobe's original distribution is reachable today, so the files were taken
from `gettalong/hexapdf` and corroborated byte-for-byte against `yob/pdf-reader` — all 14 identical
— and against `UglyToad/PdfPig`, which agrees once one transformation is undone: it holds them with
`CR` replaced by `LF` rather than `CRLF` collapsed, which is why it was not used as the source. Each
file's sha256 and the pinned source commits are in `vendor/afm/README.md`.

**Profile.** A new `font_metrics_data_version` field names the metrics source, beside
`cmap_data_version` and deliberately separate from it: one names the tables that turn a code into a
character, the other the tables that turn a character into an advance. `profile_sha256` therefore
moves for two reasons, and artifacts from before and after are correctly non-comparable.

**Two fixtures moved, because the change made one of them vacuous.** `absent-font-metrics` named
`/Helvetica`, so after this it is measured and could no longer demonstrate typed absence — five
tests were left asserting the recovered path instead of the absent one. Its face is now `/ArialMT`.
A new fixture `absent-font-widths` carries `/ArialMT` with no `/Widths` and no `/FontDescriptor`,
which is the only remaining shape that reaches `font-widths-absent` and an absent advance at once.
The engine corpus is 43 fixtures, and the mutation survivor pin moves 65 -> 66 for the new
fixture's `junk-after-eof`, which survives on every fixture that opens at all.

---

## [0.50.0] — one refusal was answering for two different absences

**No artifact byte changes.** Only the text of an error, and only for documents that already
produced nothing.

`/Identity-H` and `/GBK-EUC-H` both reach the same refusal in `load_simple_encoding`, and it said:

> Predefined CMaps (the Adobe CJK set) are not vendored; a document needing one is refused rather
> than decoded approximately.

That is true of `/GBK-EUC-H`. It is **false of an identity CMap**: PDF 32000-1 §9.7.4.2 makes that
mapping the identity, so the code *is* the CID and nothing about the CMap is missing. What is
absent is the step after it — CID to Unicode — which here has no source at all, because the font
supplies no `/ToUnicode`. Adobe publishes such a mapping per registry and ordering and this profile
carries none; and where the descendant's `/CIDSystemInfo` ordering is `Adobe-Identity-0` the CIDs
are the subset font's own, so no published table decodes them either.

**8 of the 20 documents of a private corpus that produce no artifact are that kind.** The old sentence
would have sent a reader after a dataset that could not have helped them — and nearly did: the gap
analysis that prompted this listed "vendor the Adobe CMaps" as fixing 20 documents when it fixes 4.

`load_cid_widths` already drew this distinction correctly for *widths*, with the reasoning spelled
out under "Why this refuses every encoding but Identity". The decoding path never got it.

### Why MINOR and not PATCH

`docs/RELEASING.md` §4 says PATCH only when output is byte-identical for the same input, and stderr
is bytes. Every artifact this build emits is byte-identical to 0.49.0's — verified across all 981
corpus documents: exit codes unchanged, markdown unchanged at 2 646 129 characters, no-artifact
count 18 both sides. A reviewer who reads "output" as the artifact alone would call this a PATCH,
and that reading is defensible. It errs the other way because 0.42.1's entry records the cost of
erring toward PATCH.

---

## [0.49.0] — a grounding element is the block now, not the glyph run

`ethos.grounding.v1` offers two granularities: coarse citable **elements** and finer **spans**
inside them, with every span naming its element. v0 could populate only one of them — with no
grouping in the engine, a run *was* the element and *was* the span. The code said so, and said what
would fix it: *"When grouping lands at v1 the element becomes the block and the span stays the run,
and this shape is already the right one."*

Grouping landed at 0.44.0 (marked content) and 0.47.0 (baseline ink). This connects it.

### What a consumer gets

A reader highlighting one quoted sentence on `irs-fw9` used to hold **970 glyph-run rectangles and
no rectangle for the sentence**. It now holds 334 elements over those same 970 spans, and
element 1 is `"Form  W-9"` with a box spanning both its runs.

| corpus | runs per citable element |
| --- | ---: |
| `fixtures/gate` (tagged US federal publishing) | **13.55** |
| `nist-sp-800-207` | **19.72** |
| A private corpus (untagged) | **1.24** |

**The same statistic means opposite things on the two corpora, and that is the honest reading.**
Where the producer declares marked-content groups the element is a real block; where nothing is
declared only the baseline join fires and the gain is small — the fragmentation that makes block
assembly hard on untagged input limits this too.

### What is measured and what is not

The grouping is `markdown::geometric_blocks`, which **calls** the clauses both projections already
join on rather than restating them, so the grounding artifact and the projections cannot disagree
about what one piece of ink is. It is `where`, never `what` — decision #19 — and it cannot cross a
baseline, so decision #21's territory is untouched.

- An element's **box is the union** of its members' measured boxes. A union of measured rectangles
  is measured; nothing is inferred.
- An element's **text is its members' own characters concatenated**, with no separator logic at
  all — because a space the page drew is a run with its own text. It is absent from `spans` only
  because it has no ink box to be cited by.
- A run a **table** already claims stays its own element, so no run is grounded twice.
- A block whose every member is ungroundable produces **no element**, and its members are counted
  in the omission report exactly as before.

### A rationale that had outlived its fact

`char_offsets` stays `false`, and the reason it gave is now spent: it said an offset "would always
be `0..len`" because element and span were the same object. An element now holds several spans and
an offset into its text carries real information. The capability is **not** flipped here — it is
`grounding-aligned` and the consuming validator enforces it, so it belongs in its own slice with
its own evidence — but the justification is corrected rather than left standing. A rationale that
has outlived its fact is the defect this repository keeps finding in itself.

### Tests

Two existing tests pinned the 1:1 shape and were rewritten to assert something **stronger**: that
every span sits in a real element and every element holds at least one span, and that an element's
box is exactly the union of its spans' boxes. Four unit tests cover the grouping itself, including
the drawn space as a member and the table-owned run that must not join.

No rule id moves — there is no grounding rule id, which is itself worth noticing.

---

## [0.48.0] — a legal hex string was fatal, and a symbolic font was decoded through the wrong table in silence

Two correctness fixes found by reading a private corpus's census rather than the code. Neither
changes a rule's **definition**, so no projection rule id moves; `parser_version` moves
`profile_sha256` as it always does.

### A hexadecimal string containing white space was refused

PDF 32000-1 §7.3.4.3: white-space characters **shall be ignored** inside a hexadecimal string. So
`<0009 000d 0020 00a0>` is exactly `<0009000d002000a0>`, and the `bfrange` array form
`[<0066 0066 006C><0066 006C>…]` is three ligature destinations. `hex_of` required every character
between the brackets to be a hex digit and reported `malformed` — and because `extract`'s page fold
returns the first page error, **one stray space in one font's `ToUnicode` CMap cost the entire
page**.

Two documents of 981 hit it. One went from **no artifact at all to
4 970 characters** — a page carrying a table and a full abstract. Corpus effect: documents with no
artifact **20 → 18**, non-empty Markdown **733 → 735**, and **zero** documents lost a character.

Reading white space as a syntax error was not a stricter reading of the specification. It was a
wrong one.

### A symbolic font was decoded through `StandardEncoding` and the artifact did not say so

§9.6.6.2 gives `StandardEncoding` as the fallback for a **nonsymbolic** font. A symbolic font's
built-in encoding belongs to its own font program, which this profile does not read. Applied
anyway, a TeX math font decodes to the wrong characters — CMEX10 code 90 is `integraldisplay` and
arrives as `Z`, code 88 is `summationdisplay` and arrives as `X` — while the run reports
`scalar_code_mismatch: false`, because one code did produce one scalar. It was simply the wrong
one.

**The decode is unchanged, and that is a measured decision rather than a deferral.** 42 of 981
documents carry such a font, and the symbolic flag does not separate the two populations that
condition covers:

| font | what it is | decode through `StandardEncoding` |
| --- | --- | --- |
| `MathematicalPiLTStd-1`, `CGMathsBase`, `MTEX` | genuinely symbolic | **wrong** |
| `Europa-Bold`, `NewBaskervilleStd-Roman`, `EhrhardtExpMT` | ordinary prose that sets the bit | **right** |

Checked directly: the `Europa-Bold` document projects correct English. Refusing on the flag would
have dropped correct text from most of the 42 to fix a minority, which is `O21` inverted. Separating them needs the
embedded font program's own encoding, which this profile does not read.

So the fix is the disclosure, because **the defect was the silence, not the substitution**. New
document-scoped limitation `symbolic-font-builtin-encoding-assumed`, on **36 of 981** documents —
42 predicted, minus 2 that produce no artifact at all, minus 4 that name
`/BaseEncoding /WinAnsiEncoding` inside an encoding dictionary and are therefore decoded exactly as
the document asked. **Zero** documents changed a character, a node count or an exit code.

### What this is not

It is **not** a step toward vendoring the Adobe predefined CMaps. Measured, that buys less than the
`predefined-cmaps-not-vendored` limitation implies: of the 20 documents that produce no artifact,
**4** name `/GBK-EUC-H` and would be fixed by it; **8** name `/Identity-H`, which is not a
predefined CJK CMap and needs CID→Unicode tables instead; 3 need the embedded font program's
encoding; 5 were malformed `ToUnicode`, 2 of them fixed above. The error text for the
`Identity-H` group currently blames the unvendored CJK set, which is misdirection and is worth
correcting before anyone acts on it.

---

## [0.47.0] — an untagged PDF projected one block per run, and the median block was two characters

Until this release a run the document declared nothing about joined with nothing. `group_key`
returned `None` for any run without a structural locator, on the standing rule that **absence is
never a group** — written after an earlier draft read `mcid: None` as a group and welded
`nist-sp-800-207`'s vertical margin stamp into `Thispublicationisavailable…` across 156 pt of white
space, 59 times per document.

The rule was right and its scope was wrong. On a corpus where nothing is tagged, *every* run took
that path. Measured over all 981 born-digital PDFs of a private corpus:

| | before | after |
| --- | ---: | ---: |
| median characters per Markdown block | **2.0** | **3.0** |
| median share of blocks ≤2 characters | 60% | 41% |
| documents ≥95% such blocks | 163 of 733 | **41** |
| **share of all extracted text in those documents** | **52%** | **7%** |
| documents ≥200 characters *and* <50% tiny blocks | 277 | **351** |

### What changed

Two runs now join when they are **the next ink along one baseline**: same page, same region, same
stream (page furniture is not body text), same `origin_y`, drawn after rather than over, and no gap
the page drew. Absence is still never a group — what licenses the join is not the missing
declaration but the ink.

**`advance` is not an ink width, and that is the whole of the safety argument.** A table cell is
commonly drawn as one run whose advance is the *cell pitch*, so `origin_x + advance` lands inside
the next cell and a gap test reads ~0 across 120 pt of white space.
A chemistry paper draws `AC` at `origin_x` 31 181 with an advance
of 12 053 — 6 026 per glyph, against that font's median of ~330 — and the next cell's `AA` begins
at 43 229. Read naively they join and emit `ACAA`, a token the page draws nowhere.

So a run's reach is capped at `glyphs × the document's own median advance-per-glyph for that
(font, size)`, measured on the document being parsed. The bound this buys is **provable rather than
measured**: acceptance requires `next.origin_x ≤ prev.origin_x + glyphs × reference + 12`, so reach
per glyph can never exceed one reference glyph plus `12 / glyphs`, however badly `advance` lies. A
font seen once has nothing to corroborate against and is refused.

**No new constant.** The only number is the existing 12-centipoint quantization epsilon, now named
`INK_EPSILON_CENTIPOINTS` instead of a bare literal. The two other multipliers are 1 — one glyph's
width per glyph, one glyph of permitted overlap. A pitch-relative gap epsilon (`gap ≤ k × pitch`,
k ≈ 0.18) was measured and **declined**: Latin has a trough to site it in and CJK has none, because
CJK draws no word spaces, so it would be a measurement on one script and a tuned knob on the other.
That is why the `newspaper` family — 111 documents, the worst — is **not** fixed by this release.

### Two new census codes, counted apart on purpose

`baseline-run-joins-abutted-v1` and `baseline-run-joins-spaced-v1`, beside `mcid-run-joins-v1`. The
abutted form asserts two runs are one word; the spaced form only reproduces a space the page drew.
A join this engine measured is a weaker claim than one the producer declared, and pooling them
would erase exactly that difference. Read together on one document they are a derivation profile:
on a tagged document the producer's declaration dominates, on an untagged one every boundary
removed was removed on geometry alone.

The fallback emits `source`, never `source_continuing`, so **a `source` segment gains a node id
only from a producer-declared join or a hyphen closed up — never from geometry.** The seam between
two runs this engine joined stays addressable to the byte.

### What did not change, verified rather than asserted

- **No text moved.** The coverage census balances on all 961 artifacts: 1 623 979 emitted +
  106 184 dropped = 1 730 163 in representation.
- **42 of 48 fixtures are byte-identical**, including all 40 engine fixtures and both tagged IRS
  forms — everything there is declared, so the fallback never fires.
  `fixtures/engine/markdown-two-blocks/document.pdf` still projects as two blocks, which matters
  because it is the only end-to-end evidence for `capabilities.markdown` and `capabilities.html`.
- **No table was flattened.** Pipe counts are identical in all six changed gate documents. A
  table's runs reset the join state, as they did at v2.2-S1 — the reset measured at TEDS 0.104 → 0.000
  when an earlier draft was tried outside the projection.
- **The welding disaster does not reproduce.** `Thispublicationisavailable`, `NISTSP`, `ZEROTRUST`,
  `207ZERO` and `from:https` occur **zero** times on `nist-sp-800-207` before and after. The blocks
  the join creates there are `IST`, `-207`, `ER`, `T A`, `RCHITECTU` and `vii` — partial
  reassembly of the *horizontal* running head, longest 9 characters.
- **Zero fabricated tokens** (`ACAA`, `8DBBACAA`, `000000.26`) across all 961 documents.

### The suite could not see any of this, so a fixture was added

Every engine fixture stacks its runs on distinct baselines, so a rule keyed on "same baseline, next
ink along it" changed nothing in the CLI suite and passed it unchanged — the same blindness the
0.44.0 slice recorded. `fixtures/engine/untagged-shredded-line/document.pdf` is the tripwire: four
runs at one baseline in a font with real ink metrics and no structure tree, three abutting exactly
(12 points per glyph: 72+36=108, 108+24=132, 132+12=144) and a fourth 40 points further on. It
projected `Yar` / `ro` / `w` / `Separate` and now projects `Yarrow` / `Separate`.

Three mutants were watched failing, each caught by exactly the test written for it: dropping every
guard in `ink_sequenced`, dropping the reach cap (caught **only** by
`a_run_whose_advance_is_the_column_pitch_is_not_joined`), and making `LineKey` ignore the baseline
(caught **only** by `runs_with_no_declaration_join_only_along_one_baseline`).

### Both projection rule ids move, again

`markdown_rule` `markdown-blocks-v4` → `-v5` and `html_rule` `html-blocks-v4` → `-v5`, together,
because the clauses live in `markdown.rs` and `html.rs` calls them rather than restating them.
`profile_sha256` moves with them. MINOR rather than PATCH: the emitter produces different bytes for
the same input, which is `docs/RELEASING.md` §4's test.

### Not fixed, and named so the number is not mistaken for the whole

`newspaper` (111 documents) still reads at a median 90% sub-3-character blocks. CJK inter-glyph
tracking sits above the 12-centipoint epsilon by construction, and reaching it needs the
pitch-relative epsilon this slice measured and declined. The epsilon's own justification also does
not cover this population — it was measured on *declared* pairs of *one Latin document*, and the
13–150 centipoint band that is empty there is not empty on undeclared CJK pairs. That is now stated
on the constant rather than inherited silently.

---

## [0.46.1] — five of the six XHTML heading levels were reached by no test at all

`xhtml_heading_level` maps `h1`…`h6` to levels 1…6, and always did. Replacing the **h2–h6** arms
with `None` and running the whole workspace failed **zero** of roughly 1 300 tests.

Every `<h2>`–`<h6>` in every EPUB could have projected as a paragraph — in both syntaxes — and the
suite would have stayed green. That is 0.43.0's headline feature, verified at one level out of six.

### Why the gap existed, which is the interesting part

The **PDF** half of the same function has been guarded at every level since it shipped, by
`a_heading_role_from_the_tree_projects_as_a_heading` — a hand-built representation, for the reason
its own doc comment gives: *"no fixture in either corpus carries a heading role."*

The **XHTML** half, added at v2.2-S0, got no such test. Its only coverage was one end-to-end
assertion over `fixtures/office/book-spine/book.epub`, and that publication contains an `<h1>` and
no other heading. So the coverage was as complete as the fixture happened to be — which is this
repository's recurring defect wearing its politest face: not a guard that reads its subject
wrongly, but a guard that reads only the part of its subject the corpus supplied.

A fixture could not have closed it cleanly. Six levels through a real publication means a fixture
edit, a digest move and a golden move for a fact none of those are about. The end-to-end path was
already proved at `h1`; what was missing is that the **level follows the element**, and that is a
mapping, so it is now tested as one.

### Added

- **Four tests**, two per projection: all six levels at their own depth, and the near misses that
  the exact-match doc comment always promised and nothing checked — `hgroup` (which the comment
  names), `h7`, `h0`, `h11`, `header`, `hr`, `h`, and `H1`/`H2` (XHTML is XML and case-sensitive,
  so these are different elements and must not become headings).
- **`epub_repr_of`**, the page-less test builder whose absence *was* the gap: with no way to make
  an `EpubBlock` node, every test of that path had to go through a whole publication.

Three mutants were watched failing in both projections: `h2`–`h6` to `None` (the exact defect that
passed before), one level off by one (`h4` → 3), and an exact match replaced by a prefix test —
which is what turns `hgroup` into a heading, the case the doc comment warns about.

**The seal caught two errors in the new builder while it was being written**, and both were the
invariant working rather than being in the way: a page-less node parented by an invented page id,
and a payload whose geometry sidecar contradicted its own assurance block.

### Fixed

- A shipped error message in `representation.rs` loses a run of **eighteen stray spaces** mid-
  sentence, carried since 0.42.1 — *"the payload does not declare `…`"* was rendering as
  `declare` + 18 spaces + the code. Surfaced by hitting the error legitimately from a test.

### Unchanged

**Nothing this engine emits moves.** The mapping was already correct; only its coverage changed.
`profile_sha256` moves to `fa7e5994` because `parser_version` is a profile field and a build is a
build — the mechanism working, not a behaviour change.

---

## [0.46.0] — a composite font's widths were read from a key the format never puts them on

`load_widths` asked every font for `/Widths` and `/FirstChar`. That is the **simple** font shape.
PDF 32000-1 §9.7.4.3 puts a composite font's widths on its **descendant CIDFont**, as `/W` spans
with `/DW` as the default, and a `/Type0` dictionary carries no `/Widths` at all.

So every composite font fell through to "no width information" and reported an **unknown advance**
while the document supplied a perfectly good one. Measured on the 200-document
`opendataloader-bench` corpus:

| | |
| --- | --- |
| documents where a `/Type0` font was declared width-absent | **50** |
| …of which the file carried `/W` or `/DW` | **50** |
| composite fonts declared width-absent | **72** |
| …matched by a descendant carrying `/W` or `/DW` | **72** |

A 100% false-positive rate. The engine said "this document does not say" about a document that
said it plainly, on one file in four.

### What it cost, which is the part that matters

No width means no ink box, and no ink box means the node is **omitted from
`ethos.grounding.v1`** — that schema requires a bbox on every element, and fabricating one is
forbidden. So a seventh of the corpus could not be quoted, which is the one thing this engine
exists to make possible.

| | before | after |
| --- | --- | --- |
| text nodes omitted from grounding | 14 683 of 109 500 (**13.41%**) | **8 770** (8.01%) |
| documents declaring `font-widths-absent` | 51 | **1** |
| NID on `opendataloader-bench` | 0.8471 | **0.8490** |

**No text is gained or lost and the node count is identical** — 109 500 on both sides. Only what
can be expressed downstream changed. NID moves as a side effect: measurable advances let 0.44.0's
block assembly judge ink-contiguity it previously had to guess at.

### The same misattribution, one layer along, found while writing this entry

The number that belongs in the row above — *"…because the font gave no ascent/descent/BBox: 6 519
→ 131"* — **was itself misattributed**, and this entry very nearly repeated it. `extract.rs`'s
`_ =>` arm fills `NotReportedByReader` when EITHER the font metrics are missing OR the advance is,
and the sentence beneath it said, of all of them, *"their font supplies no usable ascent/descent
and no `/FontBBox`"*. A claim about ink envelopes, made over a bucket half of which was about
widths.

The two are separable with no new wire type — a run with no advance already carries
`advance: None` — so `geometry-absent-not-groundable` now counts them apart. What the corpus
actually holds, of the 8 770 still omitted:

| | nodes | is this a gap in this reader? |
| --- | --- | --- |
| no ink envelope | **130** | **yes** — the real metrics gap |
| no advance | **1** | yes |
| nothing to measure — whitespace runs | 5 592 | no; there was never a box |
| measured, and drawn off the page | 3 047 | no; the document's own choice (D4-S5) |

So the reader's own limitation is **130 nodes in 109 500 — 0.12%**, where before this slice the
artifact said 6 519 and named the wrong cause for **6 388** of them. Everything else omitted from
grounding is a property of the documents.

The one document still declaring `font-widths-absent` is a Type1 `Times-Roman` with no `/Widths` —
a genuine standard-14 case, and the only place the AFM sentence was ever true. The message that
was wrong 50 times in 51 is now right 1 time in 1.

### Added

- **`WidthSource::Cid`** — `/W` spans and `/DW`, keyed by CID. **Both** `/W` forms are read: `c [w1
  w2 …]` and `c_first c_last w`. Both occur in the wild — 1 143 and 810 entries respectively on
  that corpus — and a parser that implemented one would read the other's numbers as CIDs and build
  silently wrong spans.
- **`fixtures/engine/composite-font-cid-widths`** and **`composite-font-non-identity-cmap`**.
  Manifest `engine_owned` 39 → 41, fixtures 66 → 68, pinned survivors 62 → 64.

### Claimed only where the CID is knowable

`/W` is keyed by CID; `advance_glyph_space` is handed a character **code**. The map between them is
the `/Encoding` CMap, and this profile parses none — the standing
`composite-font-codes-from-tounicode` interim. Under `Identity-H` and `Identity-V` the map is the
identity by definition, so the code **is** the CID. Under anything else the advance stays absent,
because a width looked up with the wrong key is a plausible number for the wrong glyph, and a
plausible number is the one failure a consumer cannot detect.

The restriction costs nothing measurable: **all 78** composite fonts on that corpus declare
`Identity-H`. That is the claim `split_codes` already made in prose — *"right for Identity-H, which
is what real documents overwhelmingly use"* — and this is the first slice to put a number on it.

### Why 1 294 tests passed while this was true

**`grep -rl CIDFontType fixtures/` matched nothing**, in either owned corpus. The composite-width
path was exercised by no test at all. That is verbatim the argument v1-S6 used to justify
`image-xobject-drawn` — *"the corpus contains NO image XObject anywhere, so without this the whole
image path is untested"* — and it was available for four versions before anyone applied it here.

Five mutants were watched failing, at two layers: the `/DW` default replaced with zero, the `/W`
range made exclusive at its end, `Identity-V` dropped, the encoding refusal dropped, and the
`/Type0` dispatch removed (the original defect, restored).

**One of them found a defect in this slice's own test.** With `/DW 1000` in the fixture — which is
also §9.7.4.3's value for an omitted key — a reader that ignored `/DW` entirely still produced the
right number, and the mutant survived. The fixture now declares `/DW 900`. And the first draft of
the unit test walked the span table with its own copy of the lookup, so the exclusive-range mutant
survived there too; it now goes through `advance_glyph_space`. A guard that reads its own subject
through a private copy of that subject is this repository's recurring defect, and writing one
inside the slice that repairs an instance of it would have been a poor joke.

### Changed

- `geometry-absent-not-groundable` splits `NotReportedByReader` into "no ink envelope" and "no
  advance". Prose and counts only; no new type reaches the wire.
- `profile_sha256` moves to `cf5ee039`, on `parser_version` alone. No rule id moves.

---

## [0.45.0] — a page whose whole content was one `Do` came out blank, and said so nowhere

`extract` walks a page's `Do` operators and asks each XObject what it is. A `/Subtype /Image`
becomes a node. A `/Subtype /Form` returns `None` — this profile does not descend into form
XObjects — and until now `None` was the end of it: the placement was discarded and **nothing on
the artifact recorded that it had happened**.

So a page whose entire content stream is `q /Xf1 Do Q`, which is the shape a page-slicing tool
produces, extracted to zero nodes with `pages_failed: 0`. Nothing distinguished it from a page
that draws nothing at all.

### Added

- **`form-xobjects-not-descended`**, document-scoped, carrying a count. It fires only on documents
  that actually drew one, and says how many.
- **`fixtures/engine/form-xobject-text-drawn`** — the third member of v1-S6's `Do` pair, and the
  one placement that produces **no node of any kind**. It writes the same `Do` as
  `image-xobject-drawn` and changes the `/Subtype`, so the pair isolates exactly that. The form is
  deliberately well-formed, drawing its text through the page's own font object: a malformed one
  would also produce zero nodes, and then the fixture would prove that a broken stream is skipped
  rather than that a working one is not descended into. Manifest counts `engine_owned` 38 → 39,
  fixtures 65 → 66, pinned survivors 61 → 62 (`junk-after-eof`, as every engine fixture does).

### Why the limitation that already existed did not cover this

`form-xobject-text-not-descended` is **profile-scoped**: it rides on every artifact this engine
writes, including artifacts for documents containing no XObject at all. It states the policy and
never what the policy cost on this document. Both are now emitted, and the fixture asserts the
scopes apart — present on the form fixture, absent on the two image fixtures, while the
profile-scoped one is on all three.

This is the argument that already produced `unresolved_xobjects` and `inline_images`, two arms
away in the same interpreter: *"no image nodes" must not be able to mean "there were images and
the reader lost them".* Form XObjects were the one case it had not been applied to.

### Changed

- **The count is taken outside `capabilities.images`.** What it declares is text this reader did
  not read, not a picture it declined to emit; the capability now gates only the node. No PDF
  profile ships with that flag false, which is exactly why the branch is written down rather than
  discovered later.
- `profile_sha256` moves to `0a532bf7`. **No rule id moves, and that is worth stating**: the
  profile names the rules that decide what an artifact contains, and the set of limitations it
  declares is not one of them. A reader who found only `parser_version` different could otherwise
  conclude nothing had changed.

### Guards

Two mutants were watched failing, and they fail at different assertions: a counter that never
increments loses the document-scoped limitation, and a limitation pushed unconditionally
(`> 0` → `>= 0`) survives the positive half and dies on the negative one. The negative half is
what makes the positive one mean anything — a code that appeared on every document would be the
profile-scoped one under a second name.

`the_counter_list_is_complete` in `ethos-parser-office` caught the new accumulator on its own and
demanded it be listed. That derivation was added at v2-S13.1 against a hand-list that had shipped
short; this is the first real addition it has caught.

### Not in this slice

Descending into form XObjects. That is a reader change with its own resource-recursion, graphics-
state and cycle questions, and the count is what makes its absence legible in the meantime.

---

## [0.44.0] — a text run was its own block, and 68 112 of them averaged two characters

`nist-sp-800-207` projected as **68 112 Markdown blocks with a mean length of two characters**.
"NIST Special Publication 800-207" arrived as forty of them. `<p>Y</p><p>arr</p><p>o</p><p>w</p>`
is the same defect in HTML.

Both projections were **correct for the purpose they document** — a quote binds, the anchor map
tiles, and v1.1's gate holds — and unusable for the one their names imply. No consumer can read
that: not a person, not a retriever, not a model.

### Changed

- **One block per marked-content sequence the document itself declared.** 68 112 → **4 698**
  blocks, mean length 35. The grouping is the producer's own `BDC`/`MCID` marks, so joining
  claims nothing this engine inferred.
- **`markdown_rule` `markdown-blocks-v3` → `-v4` and `html_rule` `html-blocks-v3` → `-v4`**, both
  again, because the change is in `heading_level`'s neighbour — a rule both projections call.
  `profile_sha256` moves to `4bf3acf9`.
- **No representation changes.** `extract` output is byte-identical at equal version; this is a
  projection rule and the wire the projections read did not move.

### The rule, and why its default is to break

Four clauses. A space the page drew — in either run's bytes, **or as a whitespace-only run of its
own** — joins with one `syntax` space. A line break inside one sequence joins with one.
Ink-contiguity joins with nothing and coalesces into one `source` segment. **Anything else breaks
the block**, which is `on_different_lines`' own posture: *a missed join reads as two words the page
drew; a wrong join invents one.*

`region` is in the key because 58 of 974 groups span two of them, and joining across one welds over
a gutter — the clause `hyphen_tail` needed at D4-S3.

### Two designs this rejected, both measured before anything shipped

- **Reading absence as a group.** All 4 826 page-artifact runs on `nist-sp-800-207` carry
  `mcid: None`; grouping them per page welds the vertical DOI stamp, the running head and the folio
  across 156 pt of white space. `recalcuConfidential` again, 59 times per document.
- **Joining by default and inserting a space on evidence.** The space this corpus most often draws
  is a **run of its own**, dropped by the empty-text `continue` before any join state exists:
  `...subject to backup` + ` ` + `withholding` becomes `backupwithholding`, 3 292 word-boundary
  welds on one document. And `SynthesisReason::TjGap` does not cover the rest — it fires **zero**
  times on four of the five gate documents.

### Added

- **`mcid-run-joins-v1`** — every join, counted. Declaring 14 863 list-item joins while committing
  63 414 prose joins in silence was the asymmetry that made this mandatory. Not a `GFM_*` code:
  GFM does not cause it.

### Guards

**No existing test could observe any of this** — every CLI engine fixture is locator-less and the
shared unit builder hard-codes `mcid: 0`, so the whole suite passed unchanged while the output
moved by a factor of fifteen. Eight tests now hold the rule, and four mutants were watched failing.
One **survived at first**: the page-artifact test placed its runs 224 pt apart, so the gap clause
broke them and the key was never consulted. Making them ink-contiguous put the key under test.

### Unchanged, and checked rather than assumed

The census balances and is numerically identical — every join byte is `syntax`. **No two adjacent
`source` segments name different node ids**, still 0 of 171 418. A document that declares nothing
projects byte-identically: `markdown-two-blocks` 2 → 2, `book-spine.epub` 10 → 10,
`simple-paragraphs.docx` 4 → 4. Both projections report the same 63 414 joins, so they have not
drifted.

**No role is claimed.** This reports where the producer put a `BDC`; it decides nothing about where
a block is. `docs/19-BLOCK-SUBDIVISION-SCOPE.md` §9 measured mcid as line-like, so block size is
producer-dependent and the word "paragraph" appears nowhere in the rule.

---

## [0.43.0] — a heading the document declares reaches the projection

`heading_level` read one source. A PDF's tagged `/H1`..`/H6` became `# ` and `<h1>`; an EPUB whose
XHTML says `<h1>` in as many words became a paragraph. The reader had carried the element name for
exactly this purpose since v2-S9 — *"XHTML has no such distinction, so it is left false and the
element's own name is carried beside it instead"* ([`epub.rs`](crates/ethos-parser-office/src/epub.rs))
— and the projection never read it.

**This is not L29 arriving by the back door.** `<h1>` is the document stating a heading and its
level, the same kind of statement `/H1` is, and both are `Extracted`. No font size is consulted here
or anywhere else. The rule this repository keeps is not *"only PDFs have headings"* — it is *"a
heading is a heading because the document said so"*, which is what
[`markdown.rs`](crates/ethos-parser-core/src/markdown.rs)'s module header has always said.

### Changed

- **`markdown_rule` moves `markdown-blocks-v2` -> `markdown-blocks-v3`, and `html_rule` moves
  `html-blocks-v2` -> `html-blocks-v3`.** The first time both move together. They are separate ids
  so that they *can* move apart, which was never a promise that they always would: this change went
  through `heading_level`, which both projections call. `profile_sha256` moves with them and on
  `parser_version`, to `ecc17874`.
- **No representation changes**, for any format. This is a projection rule, and the wire the
  projections read did not move — so `ethos.parser.extract.v0` and `ethos.parser.representation.v0`
  are byte-identical at equal version, and only `ethos.markdown.v1` and `ethos.html.v1` differ, only
  for EPUB.

### Not in this slice, and each for its own reason

- **ODT, ODS and ODP.** `OdfBlockKind` is `Paragraph | Heading`: the *fact* of a heading is on the
  wire and its **level is not**, because the reader does not read `text:outline-level`. Emitting `#`
  for a block the file marks `outline-level="3"` would be a false claim about structure, so nothing
  is emitted. Closing it means reading the attribute, carrying it, and settling what an absent
  `text:outline-level` means in ODF — a reader slice with a wire change, not a projection fix.
- **DOCX.** Earlier still: the reader keeps no `<w:pStyle>`, so no heading reaches the wire at all
  and the projection cannot see one. Resolving a style name to a level means reading `styles.xml`
  and following style inheritance.

**`docs/CAPABILITY.md` said "office documents project too" with no caveat and now carries one**, so
the gap is stated where a reader looks rather than discovered by projecting a book.

### Guards

Neither projection had any test over an office representation at all, which is why this defect was
invisible to a suite of 1 380: `an_epubs_own_heading_element_projects_as_a_heading` and
`an_epubs_own_heading_element_projects_as_an_h_element` assert the `<h1>`, and both also assert that
the same fixture's `<p>` and `<td>` do **not** become headings — a rule matching any element
beginning with `h` passes the first assertion and fails the second.
`adding_the_epub_source_leaves_tagged_pdf_headings_alone` covers the cheapest way for this to have
gone wrong, which is the new arm shadowing the old one.
## [0.42.1] — ink the document draws off its own page

**Six of two hundred DP-Bench documents produced no artifact at all**, exiting 2 on the
box-within-page check. The seal refuses an out-of-page box on the stated grounds that it *"means
the measurement or the coordinate transform is wrong"*. For these six it means neither.

`01030000000029.pdf` sets `9.9626 0 0 9.9626 -435.1181 674.3054 Tm` against
`/MediaBox [0 0 510.236 737.008]`. The content stream itself places the text at x = −435.1181 pt,
and the engine reported `x0 = -43512` centipoints — that number, correctly transformed and
quantized. **The measurement was right and the transform was right**: the document draws an entire
column off-canvas, because the page was extracted from a wider original. All six are that shape,
and none is marginal — every off-page origin measured lands between −435 pt and −84 pt, never a
boundary nudge at the page edge.

**This is v1-S6.2 met from the other direction.** That slice found the same seal error over
rectangles drawn around whitespace and answered it by not claiming a box; its note that *"no run
with visible text is out of place anywhere"* was true of the two NIST documents in front of it and
is false in general. Here the run draws glyphs, the font supplies metrics, and the box is real.

### Fixed

- **`GeometryAbsence::MeasuredOffPage`** — the box was measured and the **document** places it
  outside its own page box, so no page-relative rectangle exists to report. The PDF reader decides
  this while the page is still in scope, and the run keeps its text, its origin, its region and the
  `off-page-text` finding this engine already raised for exactly that content before deciding to
  refuse the document over the box. Nothing is clamped — that fabricates a coordinate the document
  does not contain — and nothing is dropped, which would be a silent erasure.
- **The absence is counted, not merely spelled.** `check_structure` requires the geometry
  declaration whenever any node is non-groundable, so a document whose only absences were off-page
  boxes would have sealed with no limitation naming them and been refused — the annotation defect
  of 0.40.0, one reason over. `geometry-absent-not-groundable` now splits by three reasons where
  v1-S6.2 split by two, and says "Three" only when the third is non-zero, so a document with no
  off-page box carries the sentence it always carried, byte for byte.

### Unchanged, deliberately

- **The seal's invariant.** Its job is to catch an engine that computed a coordinate it cannot
  justify. A reachable case that is not that is a reason to teach the producer a new spelling,
  never to widen the one check standing between a transform bug and a plausible-looking artifact.
- **Every artifact 0.42.0 could produce.** All eight gate documents are byte-identical across this
  change, measured before the version moved: a box outside its page previously refused the whole
  document, so no document that sealed under 0.42.0 has one. What changed is which documents seal
  at all.
- **No rule id and no capability flag.** `parser_version` moves and `profile_sha256` with it,
  because `measured_off_page` is a value 0.42.0 could never emit and because "this engine could not
  read that document" and "this engine refused it" are different facts about a build.

### Added

- **`fixtures/engine/ink-past-the-media-box`** — a run with real ink metrics at negative x. The
  three neighbouring fixtures each stop one step short: `crop-box-smaller-than-media` puts a
  measured box outside the *crop* box, `off-page-and-offset-box` puts an *origin* outside it, and
  `whitespace-past-the-page-edge` puts a box outside the media box around *nothing*. Its second run
  is on the page, so the absence is proved per-run rather than a page-wide give-up.
- **`every_measured_box_this_reader_emits_survives_the_seal`** — `PageGeometry::contains` restates
  `check_box_within_page`, and two spellings of one invariant is what goes stale. The sweep runs
  every engine fixture through extract and seal, so a `contains` loosened relative to the seal
  fails here. All three new guards were watched failing under a mutation that reverts the fix.

### Documentation

- `docs/01-CONTRACT.md` §5.2 said **four** absence variants and listed four; the code had five
  before this change and has six now. Both the table and the count are current.
- `docs/draft-schemas/geometry.draft.json` enumerated **three**, having missed `no_ink_to_measure`
  (v1-S6.2) and `not_reported_by_structure_tree` (v2-S24). All six are declared.


### What else this version carried, unbilled until now

**0.42.1 shipped twenty-one commits and described one.** Everything above is the last of them. The
other twenty landed between the 0.42.0 release commit and this one, and no `CHANGELOG` entry named
any of them — so this section is the bill, written late, rather than a silent omission left to
`git log`.

**Robustness, and one repair of a repair.**

- **A ZIP's declared uncompressed size was reserved before a byte was inflated**, so a hostile
  header could ask for an allocation the archive never justifies. The first fix was itself a **20x
  memory regression** and is repaired here too — the sequence is in the history because a fix that
  costs twenty times the memory it saves is worth recording as a step, not smoothed away.
- **A ZIP comment containing `PK\x05\x06` displaced the end-of-central-directory record**, so an
  archive with those four bytes in its comment was read from the wrong place.
- **A poisoned font cache aborted the run**, and an id rebase panicked on three of eight node
  kinds.
- **Every CLI entry point read the whole file before checking its size**, so a size ceiling that
  existed was enforced after the memory had already been spent.
- **Neither SDK had a timeout, and the Node SDK buffered stdout without limit.**

**Bounds, including a new flag.**

- **`extract --max-pages`** — memory tracked page count and no caller could bound it. **This is a
  feature**, and it is what makes the version number below wrong.

**A guard that had never executed.** Three SDK version guards existed and none of them ran; the
number they were guarding had drifted **six minors**, with `0.36.1` sitting in a `0.42.0` tree.

**Performance, all of it byte-identical at equal version.** The central directory was walked twice
to read one part; the canonicalization emit path stopped cloning the payload to hand it over; the
test suite was compiling unoptimized and the table gate paid **13.6x** for it; the dependency cache
never refreshed, so the optimization it existed for never landed; peak RSS is medianed now, because
one sample of it was not a measurement.

**Documents.** [`docs/18-INTERNING-SCOPE.md`](docs/18-INTERNING-SCOPE.md) — role-path interning
measured and refused — and decision 20, *a constant today is a discriminator tomorrow*.

### The version number is wrong, and is left standing

**0.42.1 should have been 0.43.0.** `--max-pages` is a feature; the ZIP end-of-central-directory
repair widens the set of archives this engine accepts, which is a reader change by the precedent set
at 0.33.0 and 0.38.0; and the font-cache repair changes which documents produce an artifact at all.
The sentence *"a PATCH … no reader changed"* was true of the slice it was written about and false of
the version it was attached to.

**It is not renumbered**, and the reasoning is worth stating rather than assuming. Nothing here is
tagged or published, so no consumer holds a `0.42.1` to be confused by; `0.43.0` is already claimed
by the slice after this one; and `profile_sha256` `686e85cb` is pinned to the string `0.42.1` in
`profile.rs`, so a renumber moves a digest to correct a label. **Recording that the label is wrong
costs nothing and loses nothing. Moving it would spend a version to hide a mistake**, which is the
opposite of what the version field is for.


---

## [0.42.0] — the cut stops discarding its own grouping

`gutter-columns-v1` divided a page into column bands, subdivided each band, and then returned only
the permutation. So a consumer received the runs of a two-column page in the right order and could
not tell the page had two columns: the engine measured the page's structure and then declined to
say so.

**This is the first half of v2.2**, by decision #19. Auto-tagging is the second half, and it was
always going to need this one first — you cannot write a tag for an untagged document without first
deciding where its blocks are. No version number was invented; v2.2 already existed and this is the
half nobody had scoped. [`docs/16-D4-SCOPE.md`](docs/16-D4-SCOPE.md) is the scope.

### Added

- **`region` on every text run** — which region of its page the reading-order cut placed it in,
  1-based in reading order, on `TextRunAttributes`. **Layout is where text sits; structure is what
  text means.** A region is `Computed` from whitespace this engine measured and is never a
  paragraph, a heading, a section or anything a role can be read from — roles keep coming from the
  document's own structure tree or from nowhere. That separation is the capability, and it is the
  thing model-based extractors conflate by construction.
- **`ci/bench.py`** — median wall time and artifact size over the gate corpus, reusing the engine's
  own `--diagnostics` rather than a clock of its own. It exists because local performance was a
  priority nothing measured. Its first finding: **the engine is linear in what it emits**, flat at
  0.015 s/MB of output across every large gate document, while cost per megabyte of *input* varies
  more than threefold. `nist-sp-800-53Ar5` is 7.5 MB in and 932 MB out, and that expansion is the
  run time.

### Changed

- **`reading_order_rule` moves `gutter-columns-v1` → `gutter-columns-v2`**, so `profile_sha256`
  moves. **The cut did not change** — same constants, same recursion, and the fifteen ordering tests
  were not edited — so two artifacts either side list the same runs in the same sequence. The id
  moves because the artifact gained a field: one naming `-v1` promises no region, and a reader who
  could not tell them apart could not tell an undivided page from an older build.
- **Markdown and HTML stop joining a hyphenated word across a column gutter.** `hyphen_tail`
  already declined to weld across a page, a heading, a list item, a cell and page furniture; a
  column boundary was one no clause could see. `recalcu-` at the foot of the left column and
  `Confidential` at the head of the right projected as **`recalcuConfidential`**, a word the page
  draws nowhere and no citation can ground. Both projections share the guard, so one clause fixes
  each.
- `reading-order-geometric-only` now also declares what a region does **not** say: it is a column
  band, so runs stacked in one column share a region however many paragraphs separate them; it is a
  flat ordinal over a recursive cut, so it never says why a boundary exists or how deeply it nests;
  and absent means no division, which is not the same claim as single-column.

### Fixed

- **`$defs/text_run_attributes` forbade `findings`**, a field the engine has emitted since v1-S6,
  under `additionalProperties: false`. Two committed fixtures produce it. The published schema said
  the engine's own output was invalid, and no test validates an artifact against these drafts.

### Refused

- **Declared document splits (D1)**, on measurement rather than principle. Of five candidate
  signals three declare navigation or numbering rather than a boundary — an outline is a bookmark,
  page labels are numbering, an attachment is a separate file. The two that would be honest do not
  occur: across all 45 PDF fixtures `/Collection`, `/EmbeddedFiles`, `/PageLabels`, `/Part` and
  `/DocumentFragment` appear **0** times, and all eight gate documents declare exactly one top-level
  structure element. A detector with no positive case is an assertion.
  [`docs/17-D1-SCOPE.md`](docs/17-D1-SCOPE.md) carries both reopening conditions.
- **A visible block separator in the projections.** A region boundary is a *column* boundary, and
  GFM `---` after a paragraph line is a setext heading underline while `<hr>` is by definition a
  *thematic* break. Both would read a semantic claim off a geometric fact.

### Notes

- **What this does not close.** A region opens only on a vertical cut, so paragraph structure on an
  untagged single-column page is still unavailable — recorded in `CAPABILITY.md`'s Cannot table
  rather than left implied.
- **Throughput**, on a quiet machine at `--repeat 3`: all eight gate documents within +3.9% / −2.1%
  against artifact growth of 0.03% to 2.1%. The undivided page allocates nothing.
- `ci/gate.sh` now locates the pinned oracle, so nine tests in `html_cli`, `markdown_cli` and
  `verify_relay` stop failing locally for a reason unrelated to anyone's change. The header's claim
  that the built-in fallback worked was wrong: it resolves against the caller's working directory,
  and `cargo test` sets that to the crate root.

---

## [0.41.0] — the engine becomes `ethos-parser`

Renamed from `ethos-engine`, and the name was wrong in two ways that only get more expensive to fix.

The mechanical one: `engine` and `engine-core` are both taken on crates.io, so the five crates could
never have been published under the names they had. **Any release required renaming them anyway**,
and doing the product rename separately would have meant two migrations.

The larger one: `ethos-engine` reads as the verifier's internals, and this is not that. The parser
and the verifier are separate products that compose. **A document parser is useful to anyone with
documents; a citation verifier is useful to a narrower set.** Naming the broader tool after the
narrower one told most of its potential readers they had found an accessory.

### Changed

- **All ten `ethos.engine.*` artifact types are now `ethos.parser.*`** — representation,
  classification, extract, overlay, and one per office format. That is why this is a minor rather
  than a rename.
- The MCP server name, the environment variables, and the CLI binary all follow.
- **The profile hash moves for two different reasons.** A PDF artifact moves on `parser_version`
  alone — its backend name is the library that reads the bytes, and renaming the crate calling it
  does not touch that. The eight office profiles move for two reasons, because their backend name
  really was the crate name.

### Deliberately unchanged

- **`ethos.grounding.v1`** — the verifier's format, owned elsewhere.
- **`ETHOS_BIN`, `ETHOS_FIXTURES`, `ETHOS_BENCH_CORPUS`** — they address the verifier's tree, so
  renaming them would have pointed the oracle harness at itself.
- **The bare English word "engine" in prose.** This is still an engine, and 2,826 sentences saying so
  would have been mangled by a substitution that cannot tell a product name from a common noun. An
  audit caught four places where a first pass renamed a manifest key and left the documentation
  describing a root that does not exist.
- **The archived patch in `docs/attic/`** keeps its pre-rename paths, because rewriting an archived
  patch would make it claim to apply to a tree that did not exist when it was written.

## [0.40.2] — the overlay note counts the tables it cannot draw

### Fixed

The overlay's per-page note exists so that **an overlay drawing only the boxes it has cannot make a
partly-read document look fully read.** Since tagged tables became first-class records carrying
absent geometry — found, real, and undrawable by construction — the note counted only the geometric
population. On one document's page it reported "0 tables … 0 marked items have no rectangle this
overlay can draw" about a page carrying two tagged tables. **Both numbers were wrong, and wrong in
the direction that reassures.**

Both now cover both populations, and the note names the third cause alongside the two it listed.
Nothing in the representation moves.

## [0.40.1] — the assurance envelope guards the parse door too

### Fixed

The assurance type says of itself that an artifact claiming completion while carrying a quarantined
page "is not a bug this type can have", and its constructor earns that by deriving coverage from the
page states and the terminal state from the coverage. **Reading took the wire's word for all three.**
A derived deserializer over five public fields is not a constructor, and the fingerprint check cannot
close the gap — **it binds a payload to itself, not to the truth of what the payload asserts.**

Demonstrated rather than argued: a real artifact was edited to quarantine a page while its coverage
and terminal state kept claiming completion, its digest recomputed with the published canonical-JSON
rules — no secret is involved, the canonicalizer was reimplemented in twenty lines and checked
against an untouched artifact first — and `ground` accepted it, exit 0, projecting from a record
whose own pages contradict it.

Deserialization now re-derives both figures the way the constructor does and refuses a disagreement,
naming which it found. **Nothing this engine emits changes** — the serializer is untouched — and all
sixty artifacts across both corpora round-trip unchanged, which is the check that the new door
refuses only forgeries.

## [0.40.0] — a node whose kind has no ink box stops refusing to seal

### Fixed

The structure check requires the geometry-absent limitation to be declared exactly when some node is
non-groundable — and an annotation, a form field and an image are each non-groundable by
construction, because **their rectangle is a number the author wrote into a dictionary, not ink this
engine measured.** The producer triggered that declaration on ink-absent *text runs* only. The two
populations disagreed and the seal enforced the wider one, so **a PDF whose fonts supply real metrics
and which carries a single annotation was refused outright** — exit 2, no representation, no
grounding, no Markdown, no HTML.

**Real files escaped by luck rather than by design.** One whitespace-only run or one metric-less font
supplies a text-run absence that fires the declaration for an unrelated reason — one document has
11,421 of the former — and every fixture carrying an annotation or an image also has an unmeasurable
lone text run, **so the combination was never built.** Reproduced by adding one annotation to a
fixture whose text does measure: exit 0 before, exit 2 after.

The same change corrects the ink sentence's denominator, which counted every node while its numerator
counted text runs — reporting "1 of 3 text nodes" about a document with one text node. **"This kind
has no ink" and "this reader could not measure the ink" are different statements**, and the artifact
already keeps them apart everywhere else.

Six of fifty-two fixtures move, every one carrying a non-text node. The office readers are untouched
and their artifacts byte-identical, **which is the check that this is a producer fix and not a change
to what the seal means.**

## [0.39.0] — the office formats stop being stranded

The largest capability gap the audit named, closed from both sides. The verifier-side revision that
was recorded as *owned elsewhere rather than refused* landed first — the grounding schema now admits
page-less media types under a version-gated union — and this slice takes it.

### Added

`ground` projects a page-less office representation into that shape:

- **`pages: []`**, because a page-less source states no page and synthesizing one is the invented
  pagination the law refuses.
- **Every element under its own node id**, because a page-less artifact carries no spans and the id a
  consumer joins back by has to live on the element.
- **The native locator serialized canonically beside the text** — opaque to the verifier, exactly
  reversible by a consumer holding the representation.
- **No geometry anywhere**, so nothing is omitted for lacking a box.

**A PDF projection is byte-identical to what this engine has emitted since M5.** The engine's own
validator mirrors the verifier's page-less rules code for code.

The refusal tests that pinned the old wall flipped into emission tests the way they were built to,
and the test-only subset validator learned the union's applicators rather than waving them through.
**Proven end to end with real binaries on both sides:** a DOCX extracted here, grounded here, checked
by the sibling verifier, and verified — grounded at element scope, **which is the precision a
page-less address can honestly claim.**

## [0.38.3] — the payload is walked once per artifact

### Changed

The emit tail the previous version named. The seal was already canonicalizing the whole payload to
hash it; printing then walked the same payload again — on a 932 MB artifact, most of the remaining
wall clock.

The seal now keeps the bytes it hashed, and the print splices them into the envelope through a joiner
that sorts keys and refuses duplicates exactly as the full serializer would — **so the spliced emit
is the full serialization by construction, and by a test that pins the two routes byte-equal.**

**The cache is derived state, not identity:** it never serializes, and equality remains the five wire
fields, **because a minted artifact must equal its own parsed round-trip.** A parsed artifact carries
no cache and takes the full pass unchanged.

Measured: one document falls from ~50 s to ~40 s. The extraction batch's whole journey now reads
100.4 s → ~40 s **at byte-identical output per version.**

## [0.38.2] — pages extract in parallel, and the artifact cannot tell

### Changed

The workspace's first threading dependency (reviewed against the dependency policy before addition)
parallelizes the per-page half of extraction. Each page runs the body the sequential loop always ran —
**carved out verbatim** — against the shared read-only handle with a page-local id allocator. A
sequential fold then walks the results in page order, rebases every id onto the document-global
sequence, folds each counter with the same saturating arithmetic in the same order, and returns the
first error in page order, **which is where the sequential loop always stopped.**

**The subtlety the byte oracle caught before commit:** a refused table candidate consumes an id it
never ships, and the artifact keeps that hole. So the fold rebases by offset and replays allocation
counts rather than renumbering emitted entities, **which would have closed every hole and shifted
every id after it.** Even the id-overflow refusal still fires at the page it always fired at, because
the replay allocates through the same guarded path.

**Proof is byte comparison at equal version** across the gate documents, the 932 MB artifact included.
**The honest number is modest and says where the next slice lives:** the 492-page document falls from
~57 s to ~50 s, because the emit tail now dominates. Amdahl's receipt, named rather than rounded up.

## [0.38.1] — the clustering lead, measured and refused

### Measured, not shipped

The audit's highest-confidence ruled-rule recommendation — cluster a page's rectangles into connected
components and judge each alone, so a stray painted box stops refusing the clean grid beside it — was
implemented in full, run against the twelve-document gate, and **refused on its numbers**:

| | before | clustering |
| --- | --- | --- |
| Macro cell-F1 | **70‰** | **63‰** |
| The corpus's best document | 590‰ | 490‰ |
| Geometric tables emitted | 18 | 112 |
| False-positive slots added | — | ~2,000 across six documents |
| Fabrication | 0 | 0 |

The best document **split into five single-dimension fragments**, because the page-global lattice was
the very mechanism unifying its form rows — and sixty-five furniture grids arrived on one document
alone. **Fabrication stayed 0, which is the "worse than a zero" shape: real text arranged into grids
that are not there.**

A single-dimension refusal was probed against the artifacts and not written: **the ten prose stacks it
clears and the fragments it would delete are the same predicate.**

The code is reverted and the per-document table is kept, with the finding the next attempt has to
answer: **any per-region ruled rule needs a region-merging step strong enough to reunify a form's rows
before it can afford to judge regions alone.**

## [0.38.0] — numeric character references resolve everywhere, and the router is shared

### Fixed

**A decision recorded rather than made, now made.** `&#233;` is a scalar written another way — no DTD
required — and six of the eight office readers refused it by name while the EPUB reader resolved it
through a hardened resolver **nine lines away**. **Every valid document containing one character
reference was unreadable in six of eight formats** — an unbounded per-document cost held against a
bounded one-time price.

All six now resolve references in text **and in the names attributes carry**: a sheet named with an
escaped accent is an address, and **refusing the whole workbook over a well-formed name was a
wrong-cause refusal.** The six rule ids move a version because the behaviour they name moved, **which
is the whole function of a rule id.**

**Named entities beyond the five predefined stay refused.** `&nbsp;` is an HTML name an XML parser
without a DTD cannot resolve, and **a name that silently became an empty string would be a character
dropped from evidence.**

The same change ends the format-dispatch fork: the MCP `extract` tool called the PDF reader directly,
**so a DOCX over MCP was refused for lacking a PDF header** — the wrong-cause refusal three earlier
slices each retired on the CLI surface while the MCP surface silently kept it. Routing now lives in
one function both surfaces call, **so a fix there is a fix everywhere**, and the PDF path opens from
the bytes the router already read, so a file is read exactly once end to end.

## [0.37.2] — the detector quadratics go

### Changed

The second half of the performance repair, on the same proof: **gate artifacts byte-identical at equal
version**, each rewrite argued equivalent at the site.

- The ruled rule's coherence precondition was cubic — every face re-scanned every rectangle, and a
  property of the rectangle alone was recomputed per pair. **Covering a face whose edges are lattice
  lines is an interval condition on the line indices**, so each rectangle now marks its covered block
  in one difference grid.
- Lattice-line lookups become binary searches with the linear scans' exact first- and last-match
  semantics.
- The cross-check's overlap test becomes a sweep that finds the same pairs and re-sorts them into the
  order the wire has always recorded — **4,096 cells made the all-pairs form 16.7M tests per table.**

Measured: the densest gate document falls 2.04 s → 1.75 s; the largest, 59.9 s → 56.7 s.

**The run-to-cell assignment scan stays quadratic deliberately:** cells can overlap, a run inside two
cells belongs to both, and a bucketed rewrite that preserved that faithfully was not worth its risk.

## [0.37.1] — the emit path stops building every artifact twice

### Changed

A performance repair **with a byte-identity proof**: at equal version, every artifact is byte-for-byte
what the previous build emitted. The proof is not a sentence — a 932 MB artifact and a second one were
compared byte-for-byte at every step, and the canonical-JSON property suite gained an equivalence law.
Measured: a 492-page extract fell from **100.4 s to 59.9 s**.

- **Canonical serialization streams.** The old route built a full document object model and then
  canonicalized it, allocating a map insert and a key string per field per node before writing one
  byte. Byte-equivalence with the old route is a property test, **refusal messages included**, and
  objects still sort at write time so the map-ordering hazard cannot reach this path.
- **The artifact-per-serialization clone is gone.** A serde attribute made the whole representation —
  every run's text and codes — clone once per serialization to re-emit the same five fields under the
  same names. A hand-written serializer emits the wire shape without it; the wire struct still owns
  parsing, where the structural checks live, and a test pins the shapes equal.
- **Fonts parse once per document** rather than per page, cached by object id **and resource name** —
  the name is part of the key because it is baked into a font's error strings, and **one object under
  two names must not share those bytes.**
- **The hot loop stops allocating per glyph**, and runs move instead of cloning. The structure-tree
  reconciliation reads a per-page index built **after** the reading-order pass, because an index built
  a line earlier is exactly the stale-index bug the join's own comment warns about — caught by the
  byte oracle during this work, before commit.

**What the adversarial review on this diff caught, fixed before commit.** A malformed-but-parseable
tagged cell can cite the same marked-content id twice, and the new index would have bound the doubled
citation twice where the old scan bound it once — proven by byte-comparison of crafted fixtures
against a pre-change binary. The streaming serializer's docs also over-claimed equivalence: it is
deliberately **stricter** on three inputs no workspace type produces, which now **refuse loudly**
instead of emitting invalid JSON or silently dropping a field.

**Named misses, left open honestly.** The payload is still serialized twice per artifact and pages are
still sequential — both are the next slices. A benchmark harness is still absent: a criterion
dependency would put ~30 crates in front of the licence gate, **which is a vetting decision, not a
patch.** The measurements are from `/usr/bin/time` on the gate corpus, method stated so they can be
recomputed.

## [0.37.0] — v2-S24: tagged tables

### Added

A **fourth** detection rule, emitting a table for each one the structure tree *declares* that no
geometric detector matched.

- **`Extracted`, where a geometric table is `Computed`** — the document stated the grid. **This
  inverts the usual intuition: the tagged table is the stronger claim.**
- **Geometry typed-absent** under a variant meaning *this source has no box*, distinct from *the
  reader could not measure one*. No box is invented; the representation schema moves for it.
- **A not-applicable cross-check, never `ok`** — it compares two derivations, and a tagged table
  supplies only one. **A stray `ok` would be the check passing a comparison it never ran.**
- **Omitted from grounding**, which requires a box, and disclosed by name.

**Measured: combined micro recall 4‰ → 502‰** (7,924 of 15,755 gold slots), 157 of 172 gold tables
emitted, 15,593 cells, **fabrication 0**. The geometric gate stays at 70‰ macro and 4‰ micro,
deliberately — **scoring a tree-derived table against the tree it came from is circular**, so the two
are measured apart. **The gate being unmoved is the proof the detector did not move.**

## [0.36.3] — v2-S23: the coverage two slices retired

### Changed

No reader moved. Two coverage claims resolved rather than left ambiguous: one verified still reachable
on the wire through a geometric-only fault, and one — a backend's catalog-scan recovery — **argued for
deletion rather than papered over with a fixture**, since it is a backend leniency the engine never
guaranteed.

## [0.36.2] — v2-S22: why ten documents produce nothing

### Added

A per-gold-table diagnostic that walks all 172 tagged tables and records, for each page: what ink it
carries, which rule built a candidate, and which precondition rejected it. **Deliberate-run, never in
CI**, and it cross-checks its own emitted tables against the extractor's before reading a single
refusal, **so a drift in the mirror is a test failure rather than a wrong number.**

**The finding: the alignment rule emitted 0 tables across all 172 gold tables.** All 17 detections are
on the two documents that draw their grids. **The engine ships a rule id, a profile field and a slice
of machinery that has never produced a table on a real document**, and a test now asserts that count
stays zero so the claim cannot lapse silently.

**And it names the precondition, uniformly.** On every gold page in all twelve documents the alignment
rule refuses at the column-gutter floor — **the text's own columns sit closer than 12 pt, which is
prose spacing, not a table gap.** That is step 2 of the rule, so it never reaches the whole-page
lattice earlier analysis blamed.

**Micro recall is stated beside the macro for the first time: 4‰**, 70 of 15,755 slots.

No detector, rule id, tolerance or profile field changed.

## [0.36.1] — v2-S21: the mutation that missed

### Fixed

A mutation kind had claimed since M7 to reach the file trailer's cross-reference pointer and instead
seeked a fixed fraction of file length — **landing 373 KB short on the largest fixture.** It now seeks
from the trailer, **shown rather than asserted.**

**All eighteen newly-refusing mutants give the same named reason.** Two fixtures leave the flip
entirely. What stopped being covered is said rather than left implicit.

The manifest did not move, **which is the one coupling an earlier slice warned about.**

## [0.36.0] — v2-S20: the nine grids the engine already rejects

### Changed

**A minor that REMOVES output.** The ruled rule now declines a grid its own **structural** cross-check
rejects, rather than emitting it with a disagreement recorded beside it.

**Why the field beside the grid was not enough:** the Markdown and HTML projections draw **every**
table the artifact carries and consult no check. **So "keep and declare" delivered nine grids to a
consumer and delivered the contradiction to nobody.**

**All three options were measured on all twelve documents and the gate cannot tell them apart** — the
macro reads 70‰ under every one. **So the decision is argued from the artifact, not from the gate.**

**The cost is twelve cell slots and every one is the empty string** — blank faces agreeing with blank
tagged cells. **No character of extracted text is lost anywhere in the corpus.** As a rate: 1,028
cells emitted and 11,307 slots predicted, to get 12 right — **one per 941 wrong.**

**Only the structural half gates, and that was measured rather than reasoned.** Gating on the whole
check refused a 2 × 2 whose only defect is one edge a **single centipoint** out — what a 1 pt stroked
rule looks like. The structural half is arithmetic on indices the rule assigned and admits no
tolerance; the geometric half compares exact boxes against a lattice built *with* one, **so it fires
on the slop that tolerance exists to absorb.**

**The gate is in one rule because it can only fire in one rule** — the other two build a cell per face
from the same lines the box comes from, so gating them would be dead code, and a test asserts it.

A shipped fixture changed its job: it used to prove the engine emits a self-contradicting grid and
says so; it now proves the engine refuses one and says why.

## [0.35.0] — v2-S19: the corpus that was never grown

### Added

**The gate corpus goes from four documents to twelve** — 2,068 pages, 172 tagged tables, 15,755 cell
slots — committed to an engine-owned root, **because a corpus you publish numbers about has to be one
anybody can re-measure.** The four had lived in a tree this repository does not own.

**Admission is a rule now, not a judgement**, with five conditions. **Personal documents are refused
on two grounds:** a benchmark corpus is committed and has numbers published about it, **which is
publication, and a digest is not anonymisation** — and a résumé's layout is not what this will meet,
so admitting one would move the number **without anyone being able to say whether the detector
improved or the corpus got easier.**

### Measured

**Macro 64‰ → 70‰ across a threefold corpus.** Read alone that is stability. **The band refuses that
reading:** 0‰..590‰, median 0‰, **ten of twelve at exactly zero**, two documents supplying all 849
averaged points, and removing one dropping the macro to 23‰.

**So neither number was ever a property of this engine.** What twelve documents establish is the
**shape**, and it is bimodal.

**Fabrication is 0 across all twelve.** Cross-check disagreements went 0 → 9, **all nine on one
document** — which detects nine tables against four tagged, contributing 11,295 false-positive slots.
**It is not fabrication:** the detector arranged real text into a grid that is not there. **And the
engine already knew** — there are exactly nine detected tables there, so the cross-check was rejecting
every one.

**A gap closed as a side effect:** the document carrying the largest share of the gate number had no
manifest entry at all. An earlier slice pinned that gap and said the day it closed the guard would
fail and bring whoever closed it back to that paragraph. **That is what happened.**

**Decision #18 was written here and NOT decided.**

## [0.34.3] — v2-S18: the gate that has never been green

### Fixed

**`cargo fmt --check` had been red since v2-S14, across four slices that each recorded a green** —
because nothing ran it. The finding underneath the defect: **no "green" in this repository had ever
been a fact.** The local gate script is now guarded against the workflow in both directions, and the
guard was **watched failing six ways** and restored each time.

## [0.34.2] — v2-S17: the two guards outside `src`

### Fixed

**No line of `crates/*/src` changed at all.** The interesting one is a guard **passing while covering
four fifths of its subject** — a floor set one below its own population, which is the shape an earlier
slice exists for.

The fix derives the floor from the enum rather than hardcoding it, and asserts *which* stages were
walked rather than how many. **Covering the verify stage was refused on principle, not on cost:** it
would report the pinned verifier's behaviour as evidence about this engine, and a byte-identical relay
**cannot have injected anything at all.**

## [0.34.1] — v2-S16: the instrument four slices rebuilt wrong

### Added

A committed code-line extractor, because **three of four ad-hoc rebuilds were wrong, each in a way the
others could not see** — which is the existence case for making it a deliverable.

**One pass over each file producing two strings of identical length**, with a seven-axis control that
**runs on every invocation rather than behind a flag** — each axis observed failing under a deliberate
break before it was trusted. It lives beside the other scanners rather than in a crate, and **it is
not a new CI job.**

**One precondition it claimed did not survive measurement**, and neither is asserted now — the
instrument does not depend on either. The one it does have, it checks.

## [0.34.0] — v2-S15: the `neither detector` cluster

### Changed

**A minor, because two of the cluster's fifteen sites are emitted wire strings** — an artifact this
build emits differs from the previous build's for the same bytes.

**The cluster moved as one**, because repairing the comments alone would have left the wire saying one
thing and the comments another.

**They were wrong at birth, not rotted.** There had been three detectors since v1-S8 while the strings
said "neither". **The substance is true and stays true** — no detector reads the header tag — and the
code was correct.

**The new wording carries no ordinal**, so a fourth detector cannot re-rot it. **The blast radius was
measured before the wording was chosen:** the representation hash moves, the profile hash does not,
the oracle does not, and neither mutation harness does.

## [0.33.1] — v2-S14.1: the guards that were never written

### Added

Two guards that two comments had named as existing. **Each was broken on purpose and watched go red.**
The first asserts the claim rather than something adjacent to it, and **the fixture is built so a lazy
implementation cannot pass it** — the table's runs are interleaved with a second column's, so the
remap is not the identity.

**One handed finding did not survive the re-check**, in the file cited as its own evidence. **That
made seven consecutive slices in which a recorded finding disagreed with the code.**

## [0.33.0] — v2-S14: the CRC-32 question, answered

### Fixed

**A minor, because a reader changed.** The ZIP reader verified a part's declared length and never its
checksum, **so a corrupted part that still inflated to the right size was read as though intact.**

**The measurement came first and decided the shape:** the refusal shipped only after the false-refusal
rate was measured at **zero over 40 valid packages and 2,370 entries**, because **refusing a valid
archive would be a regression dressed up as a hardening.** The instrument was negative-controlled, and
measured with **the engine's own decompressor** — a mirror implementation would have measured a
different thing.

**The error is named** distinctly from a length or signature failure, so a caller can switch on the
cause.

**Detection does not verify, and finding that out cost a regression.** The first version broke routing:
the entry reader runs during *detection*, so a corrupt part made the router fail closed **naming the
wrong cause** about a document that plainly is what it says it is. Measured, not reasoned.

Mutation survivors fell 36 → 31, emptying one class entirely. **The emptied class is pinned rather than
deleted**, so a mutant reappearing there reads as a regression rather than as noise.

## [0.32.5] — v2-S13.5: the two sweeps that never ran

### Fixed

Two read-only sweeps an earlier slice planned and did not run. They found that the verify-boundary
document had been claiming to hold the settled decisions *verbatim, identically* **while holding
fourteen of seventeen**, and that **two comments named tests that have never existed.**

Two clusters are named and deferred whole rather than half-repaired, **because half a repair is
worse.**

## [0.32.4] — v2-S13.4: the gate's verb, and what "embedded assets" meant

### Changed

The owner settled two of the three standing questions, recorded as decisions #16 and #17.

- **#16 — *ground* means *bind*.** Read literally the gate contradicts itself: grounding requires
  pages and *no synthesised pages* is the same sentence. Read as *bind* it is met.
- **#17 — counted satisfies v2.** Reading an office asset is explicitly not v2 — an office image has
  no page and no coordinate system, **so a node for it is a contract change rather than a reader
  change.**

## [0.32.3] — v2-S13.3: the statements that stopped being true

### Fixed

The prose half of an earlier confirmed list of false statements. **One cluster had to be one decision**
rather than a site-by-site edit. **Two errors this slice introduced were caught by an adversarial
pass**, recorded because a repair that introduces defects is worth knowing about. 1,789 candidate lines
examined; 15 confirmed mismatches.

## [0.32.2] — v2-S13.2: the roadmap reordered

### Changed

An owner decision, recorded rather than argued. The ladder after v2 becomes **v2.2 → v3 → v4**.

**OCR was renumbered rather than only resequenced**, because `parser_version` sits inside
`profile_sha256` and **a later build carrying a lower number defeats the one job that field has.**
v2.1 is now a gap, and nothing ever shipped under it. Accessibility's conditional gate is withdrawn —
**a conditional parallel lane cannot also be the mandatory next row.**

No code, no reader, no profile field.

## [0.32.1] — v2-S13.1: the guards that check nothing

### Fixed

**Not one non-comment line in any `crates/*/src` file moved.** Guards that read their own subject
wrongly, including **one token that had been dead for twenty-two commits.**

**The repair is a rule, not a number** — a module-path rule rather than a second exemption array —
and **verified by breaking it, twice.** Twelve findings confirmed and five more found by three
independent sweeps, **so "five" is a result rather than a mood.**

## [0.32.0] — v2-S13: A11's other half

### Added

**Mutation testing for the office packages**, an obligation due since v0. Every one of the sixteen
packages damaged **twelve** ways — 148 mutants, survivors pinned in five explained classes.

**A second harness rather than a second manifest root**, because the existing harness feeds every
manifest entry to the PDF opener, **so office entries would have been refused as non-PDF while every
assertion still passed.**

**The kinds are not the same six, and that is a result rather than a shortcut.** Five carry over with
their mechanics rewritten around the ZIP; one reduces to nothing for a package and is **dropped rather
than faked**; five are new, because a container has hazards a byte stream does not. **Every pair a
kind cannot apply to is pinned and counted.**

**The finding, and the reason to have built this:** the ZIP reader never verified a checksum.
Escalated rather than settled, because it is a reader change with a cost — see 0.33.0.

## [0.31.1] — v2-S12.1: the guards that were never there

### Fixed

A CI job that did not build what it claimed to. **Verified by breaking it:** with the added line
removed, the test fails and names the reason. Forty-four sites now take a floor that had not moved
while the corpus tripled underneath it.

**Twenty-eight confirmed false statements were named rather than left to be rediscovered**, and one
correction to an earlier extrapolated rate is carried with its conditions.

## [0.31.0] — v2-S12: the office readers get fuzzed

### Added

A fuzz target on the single entry point all eight office readers share. **Not hypothetical:** an
earlier slice's adversarial review found a **panic** in a decoder.

**One target rather than eight, and the evidence that one is enough** — a measured campaign showed a
corpus seeded with one valid package of each shape reaches all eight readers. **Eight harnesses would
divide one corpus eight ways and explore each branch on a fraction of the budget.**

**The campaign ran 3,808,191 executions over about 57 minutes** under a memory sanitizer with debug
assertions, and **found nothing — which is a result rather than a pass.**

**No fuzz run is added to CI's required jobs**, and the measured budget is stated either way.

## [0.30.0] — v2-S11: embedded assets, counted

### Fixed

**No office asset was being read — that alone would be an omission. What made it a defect is that the
media entries were uncounted, in no bucket at all.** One reader's unread-part prefixes did not match
its media directory, so a document with forty embedded images declared **zero** unread parts for them.

**It was also unexercised, so step one was a fixture and a failing test.** None of the three OOXML
fixtures contained a single media entry — **the blindness could not have been caught by anything that
existed.**

**A second bucket, not a wider one.** The existing code's message says its parts *carry text*, and a
picture does not. **One number cannot honestly answer *how much* for two kinds of erasure.**

**A media part is identified by where the package puts it**, which the package specification itself
names — **never by sniffing bytes and never by an extension.**

## [0.29.1] — v2-S10.2: the docs that stopped describing the code

### Fixed

Eleven statements, found by a search rather than from a handed list — **and one of the ten handed was
wrong, which is the finding.**

**Two decisions, not typos.** The draft-schema worked examples are now regenerated under one rule for
both files: they had published **two different digests for the same representation of the same
document**, and at most one could ever have been right. And three harnesses now honour the fixture-root
environment variable, **which is a behaviour change.**

**Known and owed, not fixed here:** nothing guards those identity blocks.

## [0.29.0] — v2-S10: CSV, as an argued refusal

### Changed

**No reader. The format row closes on an argument.**

**The parse is not the problem. One field is.** Every field's text would be real bytes, every ordinal a
true line count, and an empty `pages` array simply true. **Exactly one thing would be false** — the
record would claim the file *is* a CSV when nobody measured that, and the identity structure has two
fields and **no room to say "asserted".**

**The naive reason is the wrong one and is recorded so it is not re-derived.** It is not that a CSV
parse would produce nonsense on prose. It is that **the engine could never tell a wrong assertion from
a right one, so fail-closed is unreachable from inside that design.**

**What shipped is a fallthrough refusal, not a CSV detector.** A `.csv` is no longer told it lacks a
PDF header, and a `.csv` and a letter containing a shopping list get **byte-identical stderr** — **the
test only an implementation that sniffed nothing can pass.**

**The reopening preconditions are written down**, so a later slice inherits a decision rather than a
mood. Neither is met, neither is a day's work, and neither was started.

*(v2-S10.1 repaired seven claims two earlier slices left false, with no version. It recorded itself
nowhere — its own finding, arriving about itself.)*

## [0.28.1] — v2-S9.1: the erasure counters that could wrap

### Fixed

Counters that could overflow, repaired across every site — **and the lesson that a site list is not a
search.**

## [0.28.0] — v2-S9: EPUB

### Added

An EPUB block binds, and `pages` is still `[]`.

**The first time the no-pages law had to be argued rather than applied.** A navigation document may
carry a page list naming **the pages of a print edition** — real identifiers the file writes down. It
is refused because **a page record is a page with a width and a height**, and a publisher's label
about somebody else's paper has no geometry to validate against.

**Reading order is the spine, and the archive is the trap.** The fixture proves it rather than
asserting it, by storing the second spine document first.

**No style sheet is read at all**, which is the general case behind three named gaps — including a
line break between two CJK characters, **the widest gap this slice knowingly leaves.**

**Detection is exact rather than prefixed.** The container rule is shared with the OpenDocument family
and the family question is asked separately.

**An adversarial review ran before this shipped and six findings were real**, including a vacuous test
that compared two compile-time constants.

## [0.27.0] — v2-S8: RTF

### Added

An RTF paragraph binds, and `pages` is still `[]`.

**The first format here that is not a package.** No parts, no manifest, no name for itself. **The
invariant grew a fourth rule instead** — a constant part name would have let the existing rule run
unchanged **and would have been a string the document does not contain.**

**The page, said out loud** — a page break and a paper width in the plainest language any of these
formats use. Both are print arithmetic.

**A byte escape above 0x7F is declared, never guessed.** Its meaning depends on a code page this
reader does not read. **Emitting a Latin-1 character would be mojibake presented as a success.**

**One defect worth recording, because it made the whole skip rule silently off.** The router's last
line also changed, and it is not about RTF: it became the *container* question.

## [0.26.0] — v2-S7: ODP

### Added

A block binds on the draw page, and `pages` is still `[]`.

**The sharpest refusal in v2.** A presentation lists draw pages — discrete, ordered, named, counted out
loud by anybody describing a deck — with a master's page width beside them. **A page record needed
nothing computed at all, which had never been true before.** Refused on the conversion rule's own three
words: *it invents pagination.*

**This is where the PPTX argument stops transferring:** ODP puts every draw page in **one** part, so
there is no part name to lean on.

**The shape set is named, and the consequence stated rather than hidden** — no corpus of real files was
available to measure which other elements matter.

**The frame rule, measured a third time, and the atom decides again.** The outcome matches ODT and the
reason matches neither.

**Speaker notes are the erasure rule inverted**, so they are counted rather than spliced: **splicing
would be a silent *extra*, which is worse than a silent drop because a consumer cannot tell it from
evidence.**

## [0.25.0] — v2-S6: ODS

### Added

A cell binds at the position the file states.

**The address this format does not write.** OpenDocument writes **no row number and no column letter
anywhere.** A repeat count is the file saying *"and n more of these"* — **a statement of position, so
reading it is reading.** A covered cell advances the cursor and yields no node.

**The column is a number here and a string in XLSX**, because each carries what its own file states.

**The frame-alternative rule looks different here, and that is the finding:** a frame floats *over* the
sheet, so its words belong to no cell, and **there is no address at which "one displayed phrase becomes
one node" could be true.**

The wrong-cause PDF message is fixed for this family.

## [0.24.0] — v2-S5: ODT

### Added

A paragraph binds, and **the one v2 format whose file contains a page break still declares no pages.**

A soft page break records where the *producing application's* layout fell, and it moves when the font
stack, paper size or producer changes. **It is read, recognised and discarded.**

**The atom is the paragraph, not the span** — a span is formatting, and addressing by it would make the
address depend on where the author changed a font.

**ODF's own whitespace rule is applied, and that is reading.**

**An adversarial review inverted the rule.** Character data was reaching a block through elements that
are not text — an image's alt text, an embedded object's base64 **spliced mid-sentence**, a heading's
generated number, a field's cached value, furigana. **So character data reaches a block only when every
element between them is an allowlisted inline one.**

Three defects came with it: **suffix matching let a conforming foreign element shift every later
address**; a mathematics annotation shares a local name with a comment, **so an inline formula was
declared as an unread reviewer's remark**; and a one-slot skip flag under-declared nested regions,
**which is the direction the erasure rule exists to prevent.**

**Four more were found before it shipped**, including a footnote concatenated into the sentence citing
it — **a sealed, error-free, byte-identical artifact stating a phrase the document does not contain.**

## [0.23.0] — v2-S4: PPTX

### Added

A slide's text binds, and **a slide is a part rather than a page** — which is the whole of this slice's
argument. **This is the first v2 format where inventing a page would not even feel like inventing
one.**

**The locator carries no slide number at all.** A caller that wants deck position reads the
presentation part, **where it is a fact about the presentation rather than a claim baked into every
citation.**

**The shape component was going to be the shape's own id, and measurement changed it.** Across 18 real
decks — 329 slides, 3,335 shapes — the id is present every time and **unique only most of the time.**
**Addressing by it would have given one address two answers on real files.**

**What a top-level-only reader would miss, measured:** 88.2% of text elements. Descending into groups
brings it to 91.2%, **and the remaining 8.8% is counted rather than dropped** — including a slide-number
field, whose **cached** value goes stale the moment the deck is reordered.

**Alternate-content branches: one phrase, one node — and the counters still advance through the rest**,
because counting only what was read would leave every later address one short. The same holds for a
self-closing paragraph element two common libraries write: **the address must not turn on how a deck
was serialized.**

**One rule moved to a module of its own**, because **three of the nine defects the previous slice's
review found were two copies of one rule disagreeing.** Both existing suites passed unaltered across
the move, **which is what made it a move rather than a rewrite.**

**Three more defects found before shipping**, all *a right address pointing at the wrong thing.*

## [0.22.0] — v2-S3: XLSX

### Added

A cell binds, and the artifact carries **two parts** — the first this engine has ever produced.

**Both the part and the sheet, because they answer different questions.** **The row is a number and the
column is a string, and the asymmetry is the file's** — turning a column letter into a number is
**arithmetic the file never performed and a value it never contains.**

**The part the shortcut would have skipped:** the workbook part contains no part names at all. The
sequential-filename shortcut **is wrong in ordinary files**, and every failure mode **attaches the
wrong sheet name to the right cells — a locator that is confidently wrong, which is strictly worse than
one that is absent.**

**The invariant did not have to change** — the part check was already a bijection, not a
cardinality-of-one rule.

**A formula is not a second authority:** no evaluator, and a field says whether the text is a stored
value, a cached result, or the formula's source.

**The coordinate declaration stays inert, deliberately** — measured: nothing acts on it for a page-less
artifact, and **a mode enum would have moved every PDF artifact's hash to respell a value nothing
reads.**

### Fixed

**Reviewing against the standing rules found eight defects before shipping, and fixing them surfaced a
ninth. Every one was a *silent* failure**, and three were in code whose own comment described the
hazard it had. Three of them produced **a sealed, byte-identical, error-free artifact with the wrong
text at the right address.**

## [0.21.0] — v2-S2: DOCX

### Added

The office crate exists, `extract` reads a `.docx`, and **`pages` is `[]` on the artifact.**

**The invariant now splits on the locator family** — the one thing a node cannot fake. A page-less
node's parent is a part id, `pages` must be empty, and **a measured box is refused outright, because
there is no page to check it against.** Integrity comes from a part-id-to-name **bijection**, so
nothing needs a second list.

**The locator carries a part name and two document-order positions.** No page, no box, no coordinates.
**If a field would have to be computed by laying the document out, it does not belong here.**

**A new attributes variant rather than the PDF one with fields blanked** — **a zero font size would be
three claims the document never made.**

**One new dependency, and the asymmetry is the whole argument.** ZIP is read in-crate; XML is
deliberately **not** hand-rolled, because entities, namespaces and encodings are exactly where a
hand-rolled reader silently gets **text** wrong, **and text is the evidence.**

**Measured, not feared:** the first version dropped an escaped ampersand silently. The fixture carries
one because of that.

## [0.20.0] — v2-S1: the grounding contract for a page-less source

### Changed

**A contract decision with no reader.** The grounding schema stays PDF-only in this repository —
revising it is a change to the **verifier's** contract, so that option was recorded as **blocked on a
revision owned elsewhere, not refused.**

**The finding: the page assumption is not where the scope document thought.** The seal refuses a node
whose parent is not a declared page, **so a page-less document cannot become a representation at all.**
Reaching the gate is upstream of grounding.

**One guard is about the dependency graph rather than the code:** no renderer in the lock file,
**because that refusal lapses as a transitive dependency before it lapses as a design decision.**

*(v2-S0 scoped v2 with no code and no version.)*

## [0.19.0] — v1.2-S5: the liteparse adapter, measured and REFUSED

### Changed

**No mapper, no subcommand, no foreign parser in the tree**, and the refusal is pinned by a test.

**Two walls, both in the grounding schema itself**, so no adapter could clear them per document. Their
output **cannot name its own producer**, and the schema leaves **nowhere to record that an identity was
asserted rather than measured** — **an identity that can be asserted is one that can disagree with what
it describes.** And their boxes are loose em boxes the schema cannot declare, **which would reproduce
that defect inside this repository's own artifact type.**

**What was *not* a wall is the more useful half:** the predicted coordinate blocker **dissolved**.

**No refusing subcommand**, because it would be a permanent public surface that does nothing, and
refusing *per document* would need a parser built on a guessed schema — **which would refuse real
output as malformed when the truth is that this engine guessed.**

**v1.2 is complete.**

## [0.18.0] — v1.2-S4: LangChain tools

### Added

Three tools per language, behind an optional extra and an optional peer, **so the default import still
reaches nothing but the standard library.**

**Locators travel in the artifact, never in the content.** Without the content-and-artifact response
format the artifact is stringified into the content, **and a box there is a locator a model can edit
and then cite.**

**MCP is the oracle for the summary strings, not this slice's opinion** — compared byte-for-byte, on
one fixture where nothing is omitted and one where everything is.

**The summary names the kind and never the id:** a kind is a category, an id is a handle, **and a handle
in the one channel a model can rewrite is the hazard itself.**

**No graph adapter and no trust state.** A failure **raises**, because an empty result would tell a
model its guess was merely unlucky.

### Fixed

**A false green.** Both SDK suites preferred a release build and took the first file that existed — on
a tree with a stale one that was a much older binary, **and every earlier assertion passed against
it**, because the byte-identity checks are self-consistent whichever binary they use. **They proved
what they claim, about the wrong engine.** Both now check the version.

## [0.17.0] — v1.2-S3: the Node SDK

### Added

The same three functions. **This is not a second design** — Python is the contract, and the differences
are exactly the two the language forces.

**No native addon, no TypeScript, no bundler, no test framework.** Runtime dependencies empty, asserted
from the manifest and by reading every import specifier.

**Canonical JSON ported a second time**, with two language-specific hazards handled: the default sort
compares UTF-16 units and disagrees with Rust above the BMP, and the runtime's encoder turns a lone
surrogate into a replacement character — **a silent repair of evidence**, so the port throws instead.

**One divergence is real and written down:** float-*shaped* text cannot be told from an integer here.
**The unreachable half is unreachable in practice**, because the CLI's stdout *is* canonical bytes.

## [0.16.0] — v1.2-S2: the Python SDK

### Added

Three functions over the CLI, standard library only.

**It wraps the CLI, and that is the whole design** — there is no second serialization anywhere, so
**byte-identity is a tautology rather than a promise.**

**A native extension was refused:** it would reach the library by a **second path**, which is a second
thing that can disagree with the first.

**The node lookup's checks are ported**, running the Rust implementation's own parity vectors. **A
fingerprint that were merely *nearly* the engine's would be worse than none.** The load-bearing proof
is the whole artifact reproducing the CLI's bytes, **not the five hand-written vectors.**

**`ground` deliberately does not repeat the fingerprint check** — a second check is a second thing that
could drift from the first.

## [0.15.0] — v1.2-S1: MCP over stdio

### Added

Three tools over newline-delimited JSON-RPC on a pipe. **No framework is vendored:** the ones available
pull an async runtime, **which would cost the network ban to save a few dozen lines.**

**The handle law, made mechanical.** The engine mints every locator, hands it back opaque, and
re-validates it — fingerprint first, then lookup among **that** artifact's nodes. **A forged id fails
closed: an empty answer tells a model its guess was unlucky; an error tells it the guess was not
admissible.**

**No tool argument carries geometry**, and a test reads the advertised schemas so the rule is enforced
**against the wire rather than against a reviewer's memory.**

**Statelessness is not a limitation here** — passing the artifact back **is** the session, so there is
no server-side table of documents whose keys a model could enumerate.

*(v1.2-S0 wrote the handle law down before the first host that could break it, with no code.)*

## [0.14.1] — v1.1-S4: HTML, under the same four laws

### Added

`ethos.html.v1`. **The Markdown rule id did not move**, so the Markdown a document produces is
byte-for-byte what the previous release emitted.

**Why this is a slice and not a stylesheet: GFM cannot say `rowspan`, and HTML can.**

**The two dropped erasure codes are dropped because HTML does not commit them, not because of their
names.** Three of six describe faults in the *record* and are kept. The span code is **recomputed**,
not dropped — a merge costs HTML nothing *unless the grid cannot hold it*.

**No header cell appears anywhere**, because a header row would be this exporter deciding what the
document meant. **GFM had no such choice, which is why the earlier slice owed a code for it and this
one does not.**

**Entities are emitted whole as `source`**, unlike the pipe escape: an entity **replaces** the
character, so the census is told it stands for **one** character rather than four. **Inverting a source
segment on this artifact therefore means HTML-unescaping it.**

**A fragment, deliberately.** **Embedding a fragment is one concatenation; unwrapping a document is a
parse.**

**One shared census function**, so the two artifacts **cannot** disagree about what a document
contains.

## [0.13.0] — v1.1-S3: the hyphenation join

### Added

A word the page broke across a line reads as one word in the Markdown. **The export joins; the
evidence record does not** — extract still emits both halves with the hyphen, **because this project
does not guess in the record.**

**Two clauses were found by measuring, and each was a real defect.** Without the baseline clause the
rule welded two fragments of *one line* — **the only place it fired on the entire benchmark corpus, and
it fired wrongly.** Without the furniture clause it welded a running head onto body text, producing **a
word on no page.** That also took away the per-run handle a consumer needs to drop furniture itself.

**So there is a quote that reads perfectly and does not ground.** The map holds one source segment
naming **both** runs, the removed hyphen sits in a named character bucket, and the census balances.

**A character bucket rather than a structural erasure**, and that is the whole test for which census a
disclosure belongs in.

**The golden needed a third fixture**, because the existing one's font declares no ink metrics, so the
verifier would find nothing and refuse every quote. **A model handed that Markdown would cite it
without hesitation, and the page never drew it.**

## [0.12.0] — v1.1-S2: GFM tables and lists

### Added

**A cell's runs are emitted once**, so the census balances and a table-free document comes out
byte-for-byte as before.

**The record had to carry the link, because a source segment must name a node.** A consumer holding
only the string can get back two ways and both are wrong — **re-run the geometry, which can drift from
the detector, or match the text, which is a guess the moment two cells hold the same word.** **The law
forced the field.**

**The erasures are a second census with integers**, because a dropped-character bucket for them would
read `0`. **The header claim is counted once per table, not once per cell** — **counting its cells would
make a wide table look like a worse lie than a narrow one when both told exactly one.**

**Trailing empties stay**, and **the escape is syntax while the character it escapes is source.**

**Lists come from the tree or not at all**, and the marker is always a dash: **a doubled marker is ugly;
deleting the document's own characters to make it pretty is the erasure this rule is about.**

### Removed

The blanket table limitation is **deleted, not reworded** — **a limitation that outlives the gap it
describes is worse than none, because a reader acts on it.**

## [0.11.0] — v1.1-S0/S1: Safe Markdown

### Added

`ethos.markdown.v1` — the string, the anchor map, and a character census, **as fields of one artifact.**
A companion file is a thing a pipeline strips; a field is not.

**The map tiles, and the tiling is checked on construction *and* on parse**, so a hand-edited file
cannot smuggle a hole past the type.

**Two segment kinds and only two.** No "probably source" — **that would be a confidence field wearing a
different hat.**

**Headings come from the tree or not at all.** Measured: **no fixture in either corpus carries a heading
role**, so the branch is proved by a unit test over a hand-built representation — **the honest way to
test a path the corpus cannot reach.**

**The verify golden is the whole point of the slice**, and step five is what means something: a string
that is **real text in the Markdown that the document never drew.** A consumer quoting the `.md` alone
cannot tell it from a sentence the page contains; with the map it is mechanical.

## [0.10.0] — v1-S8: stroke-ruled tables

### Added

The third detection rule, taken out of the attic and shipped.

**Both of the parked rule's failures were one defect: it never read the page's vertical ink**, so
"where are the columns" was decided by where horizontal rules happen to end. The coherence step moved
onto the lines, **which fixes both symptoms at once.**

**And the tax form stays silent on a principle, not a special case:** a face whose four edges are a form
field's four edges is that field's box. **No new constant.**

**Measured:** one document 246‰ → 259‰, macro 61‰ → 64‰, the tax form held at **0** tables, fabrication
**0**, cross-check disagreements **0**.

**It comes back one row short, and says so.** A shape match is unreachable while the rule against
invented coordinates holds — **the top edge is not in the file.** The old limitation is **retired and
replaced** by one stating the offset — the third code to hold that position, **each removed rather than
reworded.**

**What it still gets wrong, reported rather than tuned away:** 136 false-positive slots against 12,
mostly bands whose interior column lines *are* stroked. **A producer who does not tag a table is not
evidence that no table is there**, so they are kept and the cost reported — page precision 1000‰ →
928‰.

## [0.9.0] — v1-S7b: detector calibration, the gate at 61‰

### Changed

**The prescribed calibration was a no-op and was not taken.** The gutter floor read as a cliff is the
*first* sub-floor gap, not the smallest; disabling it entirely leaves the corpus **scoring
identically.** **A rule-version event that versions nothing is worse than none.**

**The candidate handed to the alignment rule is the whole page. The floor is not wrong; it is
unreachable.**

**Segmentation and marked-content grouping were both built, measured and reverted.** Segmentation
emitted 141 tables against 10 and got 72 of 1,302 cells right; it **routes the gutter floor around
itself**, removing a fabrication guard. Grouping alone **changed every number by nothing**; combined
with bands it produced the project's first non-zero fabrication count.

**What all five repairs missed:** **the alignment rule emits zero tables on the entire corpus.** Five
slices went into a rule the gate never exercised.

### Fixed

**Asking the other question found a real defect.** The ruled rule required every face to be covered by
*some* painted rectangle — and a page-background panel answers yes for all of them at once, while the
same rule separately discarded that panel as the table's own border. **One rectangle cannot be both the
only evidence a face exists and not a cell.**

Detection precision 900‰ → **1000‰**, cross-check disagreements 2 → **0**, the gate 43‰ → **61‰**, **no
true positive lost.** The ruled rule also gained a way to declare a refusal at all, **which it had
never had.**

*(v1-S7a built the labelled set and the harness with no version bump, deliberately. It changed no
detector and improved no number: **it built the instrument, pointed it at the corpus, and reported what
it saw. The number it reported was bad.**)*

## [0.8.2] — v1-S6.2: a run that draws no ink has no ink box

### Fixed

**Two real NIST documents produced no artifact at all**, exiting 2 on the box-within-page check — on
491 of one document's 492 pages. **Two of the three real benchmark documents were unreadable, and had
been since the check was written.**

**Every offending box is whitespace**, measured across all of them rather than sampled — spaces at a
one-point font size past the right edge, a producer idiom. **No run with visible text is out of place
anywhere.** The transform was never wrong; the seal was refusing two documents over rectangles drawn
around nothing.

**The contract had named the gap and left it unfilled.** Typed absence exists so that *could not
measure*, *nothing to measure* and *not asked to measure* are three answers — and there was no variant
for the second. Added, and deliberately not counted toward the ink limitation: **the reader could
measure; there was nothing there.**

**The hard refusal stays.** It caught the previous slice's crop-box regression, **and softening it would
have let that ship silently.**

**Blast radius:** 150,425 nodes lose a meaningless box; **zero** conformance fixtures change. **A
citation anchored to a rectangle around three spaces was never evidence.**

## [0.8.1] — v1-S6.1: code width comes from the font, not its decoder

### Fixed

A **simple** font declaring a two-byte Unicode codespace had its single-byte codes read two at a time.
The specification is unambiguous, and **the doc comment one line above already said so; the code did
not do it.**

**Measured, not estimated:** 2,426 mis-split fonts in one document, and **8,417 text runs omitted** from
another's artifact — with what survived visibly damaged.

**Why six slices passed green over it:** every conformance fixture uses a font with no Unicode map.
**The shape that breaks appears in zero owned fixtures and in every real document.**

**The dishonesty is the worse half.** The lost runs were declared as a *broken font encoding on the
document* — **a false statement about a conformant document.** **A declaration that misattributes is
worse than no declaration**, and this one would have sent someone to fix a document with nothing wrong
with it.

**Composite fonts are declared rather than left to be discovered**, being correct for the encoding real
documents overwhelmingly use and unverified for anything else.

## [0.8.0] — v1-S6: images, findings, and the overlay

### Added

- **Findings are observations, and the run stays** — flagged, in reading order, with text and origin
  intact. **A competitor deletes low-contrast text and returns a page that looks clean.**
- **The render mode was already tracked and read by nothing**, so the defect was **silent mixing, not
  data loss.** What was missing is that anyone could tell.
- **An image node is a placement and a digest, never a picture and never a caption.** Hashed **as
  stored**, so the fingerprint cannot depend on this engine's decompressor. **An artifact is a record
  about a document, not a second copy of it.**
- **The painted rect is the matrix, not the pixel count** — **a 4000×3000 photograph scaled into a 2 cm
  thumbnail is 2 cm of page.**
- **A third kind of box, kept apart from the other two.** A rotated placement is typed not-axis-aligned
  rather than given a bounding box, **which would claim page area the picture does not cover.**
- **The overlay marks and never edits**, with a per-page note counting what has **no** rectangle —
  **the criterion is that absence is visible, not just presence.**

### Fixed

**The page transform discarded the box's origin**, so every coordinate on a page whose media box does
not start at the origin was shifted. Not one document in either corpus has such a box — measured across
all 67 available — **which is why it survived six slices.** It had to be fixed before an off-page
finding could be honest: **a fabricated security finding is worse than none.**

### Not shipped

**Page rasters, by decision.** No renderer clears the dependency policy, and shelling out would put an
unpinned binary between the document and the artifact. **The setting records the not-emitted state
anyway**, so a renderer arriving later is a hash event rather than a silent change of meaning.

## [0.7.0] — v1-S5: multi-column reading order

### Added

`gutter-columns-v1`. **A new id, not a bump** — **bumping in place is the one move that makes two
artifacts look comparable while their orders disagree.**

**The evidence is whitespace, and only whitespace.** Nothing counts lines, runs or characters. **The
guard is vertical overlap, not a width**, which separates two columns from a heading above an indented
list. Its cost is stated rather than hidden.

**Separate constants from the table rule, even where the number is equal** — **a tuning pass on table
detection must not silently reorder every multi-column document.**

**One order.** The run array *is* the reading order; **a second sequence would reproduce the defect it
was meant to fix.** **Tables are atoms**, so a cut cannot shred a grid into fake columns.

### Fixed

**A cut leaked its sort**, so an uncut block came back ordered by baseline — **which on a real
two-column booklet turned pages that were already column-major into line-by-line row-major reading.**
Measured, fixed and pinned.

**Classify is untouched.** **A reading-order rule is not a page-complexity detector.**

## [0.6.0] — v1-S4: forms and annotations

### Added

Widgets and annotations as typed, distinguishable nodes. **Annotation text is never page text.**

**Measured before writing anything:** extraction reads page content streams and nothing else, so those
strings were **never** reaching a text run. **The defect did not exist here and this slice is purely
additive** — worth recording, because the opposite finding would have made it a repair.

**Walked from the page, not from the form.** A field names no page; its *widget* does. That gives every
node a real parent, one node per widget rather than a field plus a clone, and **makes an orphan
detectable as a field no page walk reached.**

**Two new node kinds, and the rule that permitted them.** Earlier slices refused kinds for facts an
existing node already carried — and **a field's value and an annotation's comment are carried by
nothing**, because no content stream draws them.

**A new locator variant, not a fabricated origin.** The declared rectangle is a different type from
measured geometry, because **measured means ink and a declared rect is a number the author wrote.**

**Flag bits this profile has no name for are kept as raw bit positions**, because a flag nobody named is
still something the document said. **A hidden annotation is flagged and kept** — honouring a rendering
instruction by deleting content is an undeclared edit.

**The tax form measured:** 199 widgets, **0 tables still**, and its 126 text fields report absent rather
than empty string — **a blank form is not a form filled in with nothing.**

## [0.5.0] — v1-S3: tagged-PDF structure trees

### Added

`struct-tree-v1`, binding a run **only on exact `(page, id)` equality** — nothing fuzzy.

**Four locator states, because they are four different facts**, and collapsing any two loses something
real. **Artifact runs stay in the node list, flagged** — a reader that deletes running heads has
silently edited the document, **and the edit is undetectable downstream.**

**A second cross-check under its own new id**, not the existing one widened: **one id meaning both would
leave a reader unable to tell which pair of derivations disagreed.**

**Three things this slice deliberately does not do:** no reordering (with a guard test asserting the
module contains no sort); no new node kinds; and **no using tags to fix a detector** — **a tagged grid
does not rescue an untagged one.**

**Absence is named on both sides and invented on neither**, through four conditional limitations —
including one for content this profile does not resolve, because **an unread id is not an absent one.**

## [0.4.0] — v1-S2: unruled tables

### Added

`unruled-align-v1`, **a separate rule id rather than a version bump**: *the document drew this grid* and
*a detector inferred it* are claims of very different strength, **and one id could not tell them
apart.** Every table now says which rule found it.

**The detection setting became a structure**, because a single string could not distinguish "looked and
found none" from "never looked".

**Coherence is the alignment analogue of the ruled rule's coverage precondition.** Measured on the tax
form: its text implies **23,276 faces** on one page. It still yields **0 tables**, and now says it
looked and refused.

**Fold, do not grow.** Growing until a gutter appears *chains* — measured, two lines of word-split prose
came out as a 2×3 table. **The cost is the declared price of not fabricating.**

**Emission order is evidence, not a threshold.** **Every alternative discriminator is a number tuned
until the fixtures fall the right side of it.**

### Removed

The blanket limitation, **deleted rather than reworded**, replaced by one profile-scoped code and one
**conditional** document-scoped one that appears only where a candidate was actually built and refused.

## [0.3.0] — v1-S1: ruled tables, cell slots, and the cross-check

### Added

Axis-aligned path capture, the cell-position and occupancy model, a ruled-grid detector, and the
geometric-versus-structural cross-check.

**Table and cell node kinds were considered and deliberately not added** — a cell's text is a
concatenation of runs that are *already* nodes, **so emitting cells as nodes too would put the same text
in two places.**

**Two findings, both measured rather than assumed.** The conformance fixture named for a grid contains
**no path operators at all**, so it was an S2 fixture wearing an S1 name. And a first version of the
detector **fabricated a 662-cell table** on a tax form: **building one lattice from every rectangle on a
page turns any document that *contains* boxes into a grid.** The fix is the coherence precondition.

**Overlaps are deliberately not excluded by it:** an overlap is a real disagreement and belongs in the
cross-check where it is reported, **not in a precondition where it would be silently dropped.**

**Looked-but-none is a real answer** — an empty array with the key present, not a fabricated one-cell
table around the page.

## [0.2.0] — v0.1: verify, encoding, and the xref decision

### Added

- **`verify` — invoking a verifier, still not verifying.** Report bytes are relayed **verbatim**, and
  the engine has no type for a report, a claim or a result, **so there is nothing that could re-derive
  one.** A missing verifier exits 2 with **no report**: never a skip, never a stub, never a
  default-pass. The verifier is pinned by version **and binary digest**, so a rebuild is as visible as
  a version change.
- **Encoding-issue detection.** A font that cannot map a code drops its run and declares the gap with a
  count, **instead of failing the whole document** — and never emits a substitution character. A
  document that decodes *nothing* is still refused outright.
- **The xref decision, written down.** One bounded, declared repair, under five published preconditions
  chosen so that **nothing an offset points at can move.** General recovery was rejected: it makes "the
  engine read it" stop implying "the document said it", **and the whole artifact contract rests on that
  implication.**

The oracle partition moved from 11/4 to **12/3**, in the open.

### Fixed

Two guards that were passing for the wrong reason.

## [0.1.0] — v0, frozen

**Not tagged.** The freeze is in-tree.

### M7 — CLI and library freeze, exit criteria as CI jobs

**No new capability.** M7 makes the exit criteria checkable and the public surface a decision.

- **`--diagnostics`**: opt-in, stderr-only, off by default. **stdout is byte-identical with the flag
  and without.** Not an artifact, deliberately — **an object that looked like an artifact would
  eventually be consumed like one, and then a timing would be inside somebody's hash.** A test walks
  every key of every artifact at every depth, because checking that two runs match would have passed
  for a host field on a machine where the host never changes.
- **The public API is now a list**, and a test fails if the crate roots and the document disagree.
  Narrowing the PDF crate's machinery surfaced **five dead items the compiler could not previously
  see**, two of them genuinely unread state.
- **Fuzz and mutation layers.** One triage finding: a mutation that "applied" to two benchmark
  documents by matching bytes inside a compressed stream, **which would have gone green while proving
  nothing.**
- **One fail-closed hardening**, found by that triage: the content interpreter kept text shown before
  an unrecognised operator. **No artifact was ever wrong** — but the guarantee belonged to the call
  site rather than to the type, **and the test meant to cover it passed for the wrong reason.**

### M6 — the validator, and agreement with the oracle

`grounding-check` validating **structure and source binding only**, agreeing byte-identically with the
verifier across all 15 fixtures on structure, source binding, representation hash and counts.

**The scope line said "JSON Schema validation only" and that was corrected here:** the schema is
necessary and not sufficient, and **a schema-only checker would disagree with the oracle it is required
to match.**

**Double-run byte identity** over the whole path, producing identical **files** rather than merely
identical payloads. **Oracle absence is loud** — never a skip, never a stub.

### M5 — the representation, and the grounding projection

`DocumentRepresentation v0` and the grounding adapter.

**Geometry-absent nodes are omitted from the grounding artifact and counted**, with the representation
still holding the node and its locator. **No node is ever emitted with a fabricated box.**

**Omission is only ever for missing measurable geometry, and this is structural rather than reviewed:**
the call site takes **a typed absence, not a boolean**, so it cannot be reached from a quality
judgement.

**A zero-area box is a hard error in the engine** — stricter than the oracle. **Stricter-on-emission is
the safe direction and the only one permitted.**

**Lossiness is asserted, not assumed**, so nobody later mistakes a grounding round trip for proof the
representation is intact.

**One engine-authored CC0 fixture** with unusable font metrics, because the upstream corpus has none.

### M4 — capabilities, typed absence, the L1 gate

**An artifact that does not declare its capabilities has not reached "extracted", regardless of how good
its text is.**

**Every declared capability has a passing test** — a capability asserted true with no test is a build
failure. **Partial processing is terminal and visible.** **Absence is never `1.0`.** And
**capability-limited beats negative**: absence of extractable content is never evidence of absence in
the source.

### M3 — extract: runs, locators, fail-closed operators

Content-stream interpretation with the operator set **enumerated explicitly**, a native locator on every
run, measured ink boxes or typed absence, synthesized flags, and glyph codes with the ligature caveat.

**Both quote-form show-text operators are handled** — the disqualifying defect in a surveyed parser,
where the text vanishes silently and surrounding runs merge with corrupt geometry. **An unknown operator
fails closed by name.** **Horizontal scaling is applied**, which that parser does not implement anywhere.
**No box is derived from a font size.**

### M2 — classify: reason codes, two axes, three exit codes

**The caller owns the policy; the engine owns the observation.**

**Bounded cost is the load-bearing test:** a 492-page document scans **8** pages, and classify time is
flat in page count — 246× the pages for 1.7× the time. **The two phases are timed separately**, because
the backend parses the whole object graph eagerly.

**Three exit codes, one fixture each, all distinguishable** — including a missing file.

**The simplest fixture's behaviour is recorded, not tuned to match anyone.** One competitor calls it
text-based with zero text pages; another demands OCR. **Neither is the target.**

**The reasons with no sound detector are never emitted, and the artifact says so** — silence would let a
caller read an empty list as evidence of absence.

### M1 — contract types, canonical JSON, quanta

**After M1 the artifact shape stopped being negotiable and started being a compile error.**

**Integers only**; any non-integer anywhere is a hard error. **Keys sorted by code point at write time**,
tested with the map-ordering feature forced on — **and the test first proves the feature is active, so
it cannot pass vacuously.** **Profile sensitivity asserted field by field**, and the default profile
pinned by bytes and digest: **the first proves a change is detectable, the second proves it was
intended.**

**Every nested object in a hashed type denies unknown fields** — the derive does not recurse, **and
guarding only the outer struct leaves a dropped nested knob re-hashing to the unmodified digest.**

### M0 — skeleton, toolchain, dependency policy, a failing harness

**The first commit contained the oracle test and one fixture, failing.**

The gate was two conditions, because a bare test run exited non-zero **by design**. **Resolving it by
making the bare command green was forbidden** — every mechanical route destroys the milestone, and the
test's own diagnostic said so.

**The AGPL probe fails with exit code 4 naming the crate**, proving the gate fired for *that* reason —
**any non-zero exit would also match a config typo.** The oracle harness **errors loudly if the verifier
is absent**, and its environment variable is authoritative rather than a hint: **resolving silently to a
verifier nobody chose is worse than finding none, because the operator believes they know which one
answered.**
