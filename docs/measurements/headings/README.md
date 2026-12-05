# Decision #29, S3 — the heading rule's false positives, where the author's tree can say

**Run 2026-09-18** with the release build of `b06b2fc`+`bf44152` (`type-size-v1`, S1 and S2
landed, not pushed), on macOS 26.6.2, Mac16,8 arm64. Instrument: [`falsepos.py`](falsepos.py).
Raw readings: [`falsepos.json`](falsepos.json). 249 s wall, 12.5 GB peak RSS — the instrument
parses two gigabyte-scale artifacts whole, which is what the memory is.

```
cargo build --release
python3 docs/measurements/headings/falsepos.py /tmp/headings-s3
```

**The short version: §7.5's bound is met by its letter and not by its purpose.** The band over the
nine bounded documents is **0.00%..4.61%, worst `cfpb-home-loan-toolkit`**, under the 5% bound. And
across the eleven documents the rule fires on 3,266 lines and is right on 165: two documents carry
**2,979 false headings against 68 declared ones**. The rule does not ship on this measurement until
the owner decides §7.5's reserved question, and the cause is measured below.

---

## 1. Method

`docs/28-HEADINGS-SCOPE.md` §7.3's, applied to the **shipped rule** rather than a proxy. The rule's
inputs do not depend on the structure tree, but its gate keeps the verdict off a tagged document's
wire, so each of §7.1.1's eleven documents is measured twice from one file: the untouched original,
whose `pdf_tagged` locators carry the author's labels, and a copy with `/StructTreeRoot` removed from
its catalog by `qpdf` (checked by `qpdf --check`), on which the gate opens. The two extracts are
joined node by node after the instrument checks they hold the same runs in the same order — and
`crates/ethos-parser-pdf/tests/headings.rs`'s
`a_gate_document_stripped_of_its_tree_is_where_the_rule_fires` holds that join valid in the test
suite, stripping `irs-fw9` through `lopdf`.

A **line** is the rule's own unit (page, band, `/Artifact` state, baseline). Whitespace-only and
`/Artifact` lines are excluded. A line is **labelled** when a run of it carries a declared
block-level role — the innermost role of its locator walking up past inline-level elements,
`paragraphs.py`'s `block_role`. A **false positive** is a line the rule fired on whose declared role
is not `H`/`H1`..`H6`; the **FP rate** is false positives over labelled lines.

## 2. What was measured

| document | heading items | labelled lines | declared heading lines | fired | true | **false** | FP rate | recall |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| irs-f1040sd-2025 *(counts only)* | 8 | 120 | 9 | 3 | 1 | **2** | 1.67% | 11.1% |
| irs-fw9 | 28 | 697 | 28 | 26 | 26 | **0** | 0.00% | 92.9% |
| nist-sp-800-218 *(counts only)* | 7 | 1,848 | 7 | 540 | 7 | **533** | 28.84% | 100.0% |
| nist-sp-800-207 | 56 | 1,882 | 57 | 5 | 0 | **5** | 0.27% | 0.0% |
| nist-sp-800-171r3 | 193 | 4,075 | 180 | 10 | 6 | **4** | 0.10% | 3.3% |
| nist-sp-800-37r2 | 1,341 | 7,924 | 957 | 38 | 16 | **22** | 0.28% | 1.7% |
| nist-sp-800-161r1 | 451 | 12,780 | 454 | 13 | 0 | **13** | 0.10% | 0.0% |
| **nist-sp-800-53Ar5** | 52 | 80,090 | 61 | 2,506 | 58 | **2,446** | 3.05% | 95.1% |
| nist-sp-800-53r5 | 699 | 21,513 | 389 | 41 | 10 | **31** | 0.14% | 2.6% |
| **cfpb-home-loan-toolkit** | 96 | 911 | 83 | 61 | 19 | **42** | **4.61%** | 22.9% |
| irs-form-1040-2025 | 15 | 233 | 24 | 23 | 22 | **1** | 0.43% | 91.7% |

**By §7.5's letter: met.** The nine bounded documents sit at **0.00%..4.61%, worst
`cfpb-home-loan-toolkit`**. The two counts-only documents, reported beside their rates as §7.5
requires: `irs-f1040sd-2025` **2** false positives of 120 labelled lines; `nist-sp-800-218` **533** of
1,848.

**On the two forms the rule is what it was meant to be**: `irs-fw9` finds 26 of its 28 declared
headings with no false positive, and `irs-form-1040-2025` 22 of 24 with one.

## 3. What the letter hides, measured

**Two documents carry 2,979 false headings against 68 declared ones.** The mechanism is the same on
both, and it is the reference, not the cut:

| document | body em the rule measured | the population that set it | what the rule then flagged |
| --- | --- | --- | --- |
| nist-sp-800-218 | **900** centipoints | the document's small type, which dominates its characters | `TT1`, **28.4%** of all characters, flagged on **94.4%** of its own — and ordinary `TT0` prose ("This publication has been developed by NIST…") beside it |
| nist-sp-800-53Ar5 | **850** centipoints | `F66`, **59.5%** of all characters — the assessment-procedure text | `TT0`, the prose font, **10.3%** of characters, flagged on **69.5%** of its own |

The char-weighted mode is the size the most *characters* are set in, and on these two documents that
is dense small type, not the prose. Ordinary prose then sits above six fifths of the "body" and every
line of it is a heading. **Excluding table runs from the reference would not have helped**: the
detector finds **0** geometric tables on `nist-sp-800-53Ar5`.

**Why the scope did not see this.** §7.3's measurement of the size clause was a *per-font*
normalisation — each run's box height over its own font's modal — which by construction cannot see
two fonts set at different sizes. The shipped rule normalises by the *document*. The proxy's 4.84% on
`nist-sp-800-218` was therefore not a prediction of the shipped rule on that document, and the
measurement above is the first of the shipped rule anywhere.

**Why `nist-sp-800-218`'s counts-only status does not hold on this definition.** §7.5 exempts it
because "one false positive moves `-218`'s by tens of points". That is true of *precision* over a
document with seven declared headings; it is not true of the FP rate §7.3 defines, whose denominator
is labelled lines. One false positive moves `-218`'s rate by **0.054 points**, and 28.84% is a stable
measurement of 533 body lines called headings.

**Why the bound does not bound fabrication on a long document.** `nist-sp-800-53Ar5` passes at 3.05%
with **2,446** false headings against **61** declared, because its denominator is 80,090 lines. §7.5's
own reason for refusing 10% — *"a rule that can fabricate more headings than the document declares is
not evidence"* — is violated here at 3.05%, forty times over. A rate over every line is the wrong
unit for that sentence on a document this long.

## 4. What this decides, and what it leaves to the owner

**It decides nothing about shipping by itself**, because §7.5 reserves exactly this: *"a breach on one
of them is an owner decision rather than an automatic refusal."* The rule is committed locally — S1
`b06b2fc`, S2 `bf44152` — and not pushed, so nothing has shipped.

**Candidate repairs, none measured**, each a new rule id with its own run of this instrument:

1. **The body is the largest common size, not the most common one.** Take the reference as the
   largest em bin carrying at least some share of the body characters (10%, say), so a dense
   small-type population cannot make the prose look like display type. On both documents above the
   prose font carries 10%–28% of the characters and would become the reference.
2. **A line in a common size is not a heading**: refuse a line whose em bin carries more than a small
   share of the body characters, since headings are rare by nature and a size holding 28% of a
   document's text is a body size.
3. **Bound the count, not only the rate**: fired lines against declared heading lines per document,
   which is what §7.5's "more headings than the document declares" means.

The first two change the rule; the third changes the bound, and both kinds are the owner's to take.

---

## 5. `type-size-v2`, re-measured — the repair the owner chose

**The owner chose "repair, then re-measure" on 2026-09-18.** Two changes, both measured here with the
same instrument over the same eleven documents — 262 s, 10.9 GB peak RSS — with the raw readings in
[`falsepos-v2.json`](falsepos-v2.json) (`falsepos.json` stays `-v1`'s, as measured):

- **The rule's reference is the larger of the most common size and the largest *common* size** —
  common meaning at least a twentieth of the body characters, on at least ten lines. Dense small type
  is common; it is not the body. The line floor is what keeps a short page's title from becoming the
  body (one 24pt line over five short ones is 9.5% of that page's characters). Taking the larger of
  the two means `-v2`'s cut is never below `-v1`'s, so **`-v2` can only remove headings `-v1` found,
  never add one**. Both constants sit inside the gaps the evidence leaves — every size above the body
  holds at most 4.2% of the characters on at most eight lines, and the smallest prose size that must
  count as body holds 10.4% on 2,418 — at the end that errs toward refusing.
- **A count bound beside the rate**: on every one of the eleven, no more false headings than the author
  declared — §7.5's own reason for refusing 10%, made checkable.

| document | declared | fired v1 → **v2** | right v1 → **v2** | false v1 → **v2** | FP rate **v2** |
| --- | ---: | ---: | ---: | ---: | ---: |
| irs-f1040sd-2025 *(counts only)* | 9 | 3 → **3** | 1 → **1** | 2 → **2** | 1.67% |
| irs-fw9 | 28 | 26 → **26** | 26 → **26** | 0 → **0** | 0.00% |
| nist-sp-800-218 *(counts only)* | 7 | 540 → **10** | 7 → **0** | 533 → **10** | 0.54% |
| nist-sp-800-207 | 57 | 5 → **5** | 0 → **0** | 5 → **5** | 0.27% |
| nist-sp-800-171r3 | 180 | 10 → **10** | 6 → **6** | 4 → **4** | 0.10% |
| nist-sp-800-37r2 | 957 | 38 → **38** | 16 → **16** | 22 → **22** | 0.28% |
| nist-sp-800-161r1 | 454 | 13 → **13** | 0 → **0** | 13 → **13** | 0.10% |
| nist-sp-800-53Ar5 | 61 | 2,506 → **43** | 58 → **9** | 2,446 → **34** | 0.04% |
| nist-sp-800-53r5 | 389 | 41 → **21** | 10 → **7** | 31 → **14** | 0.07% |
| cfpb-home-loan-toolkit | 83 | 61 → **61** | 19 → **19** | 42 → **42** | **4.61%** |
| irs-form-1040-2025 | 24 | 23 → **23** | 22 → **22** | 1 → **1** | 0.43% |
| **all eleven** | | **3,266 → 253** | **165 → 106** | **3,097 → 147** | |

**False headings fall 95%, and precision against the authors' tags rises from 5% to 42%.** The
reference moved on exactly the three documents the tally said it would — `nist-sp-800-218` 9 → 12pt,
`-53Ar5` 8.5 → 11pt, `-53r5` 10 → 11pt — and every other document reads exactly as it did.

**The rate bound: met**, 0.00%..4.61% over the nine, worst `cfpb-home-loan-toolkit`.

**The count bound: met on ten, breached on one — `nist-sp-800-218`, 10 false headings against 7
declared — and all ten are the document's own title.** "NIST Special Publication 800-218 / Secure
Software Development Framework (SSDF) Version 1.1: / Recommendations for Mitigating / the Risk of
Software Vulnerabilities", five lines on the cover and the same five on the title page, each tagged
`/P` by the producer. §7.5's "Why not 0%" paragraph anticipated exactly this: *"such a producer
labels a real display line `/P`"*.

**What `-v2` cost.** Recall on the three documents whose reference moved: `-218` 7 → 0, `-53Ar5`
58 → 9, `-53r5` 10 → 7. `-218`'s headings are 14pt over 12pt prose — 1.17×, under the 1.20× cut —
and `-v1` cleared them only because it measured the body at 9pt, which is also why it called 533 body
lines headings. `-v1`'s recall on those documents was a by-product of calling every prose line one.

**What the 147 are, read line by line on the four documents that carry most of them:**

- **Real headings the producer did not tag as headings** — the bulk. Titles on cover and title pages,
  "Executive Summary", "Acknowledgements", "Table of Contents", "Errata", "Patent Disclosure Notice",
  "4.1 ACCESS CONTROL" (all `/P` or `/TOCI`), and `cfpb`'s numbered step titles ("1. Define what
  affordable means to you", tagged as list items). The rule is right and the label is the producer's.
- **Decorative large glyphs** — rule error. Private-use icon characters and a lone `$` on `cfpb`,
  single letters on their own line on `nist-sp-800-37r2` (drop caps, figure letters). A line with no
  letters is not a heading; refusing such lines is a further change, **not built**, and would need
  its own measurement.
- **One large-type lead paragraph** — rule error. Six lines of `cfpb`'s page 5 set as a lead-in in
  display type and tagged `/P`.

**What this leaves to the owner:** whether `nist-sp-800-218`'s breach — its title, on two pages —
is accepted, since every other bound holds. S1, S2, S3 and this repair are local and unpushed.

**Amended 2026-09-18: accepted by the owner.** The ten lines are the document's title in display
type, which a reader calls a heading and the producer tagged `/P`; no clause removes them without
also removing real headings.

---

## 6. Decision #29, S4 — what the repaired rule scores on the bench

`type-size-v2` over opendataloader-bench's 200 documents, through the bench's own evaluators —
the appendix of [`../opendataloader-bench/README.md`](../opendataloader-bench/README.md) has the
method and the NID side, and [`bench-mhs-nid.json`](bench-mhs-nid.json) the per-document readings
of both builds.

**MHS 0.0000 → 0.3321** over the 107 documents whose ground truth holds a heading; **band
0.0000..0.9986, median 0.1490, worst `01030000000001` (first by name of the 50 still at 0.0000),
best `01030000000179`**; 57 rose. None fell, but none could: every one stood at 0.0000, which is why
`28-HEADINGS-SCOPE.md` §7.5 calls bar 2's second half vacuous at this first measurement and binding
at every one after. NID moved −0.0003 because a `# ` is text to its evaluator, not because any run
moved: all 67 changed Markdown files are identical to their predecessors once the markers and
whitespace are removed.

**What the bench does not measure**, stated so the band is not read as more than it is. **Level is
invisible to it twice over**: the evaluator (`src/evaluator_heading_level.py`) flattens every
heading to one tag — its docstring: a section tree that "treats all heading levels as equivalent" —
and the ground truth's 193 headings, over the 107 documents that have any, are all level one
(`28-HEADINGS-SCOPE.md` §3.5, which is why the rule has one level). So MHS scores *which* lines are
headings and the text between them, and cannot tell this rule's one level from a right hierarchy or
a wrong one. **And the bench carries no author tags**, so it scores what the rule finds and cannot
see what it fabricates — which is why S3's false-positive measurement on the eleven tagged documents
is the bound the rule ships on, and this is its recall side.

---

## 7. S5 — the font-weight clause, built and refused on its own measurement (2026-09-20)

`28-HEADINGS-SCOPE.md`'s S5 held the font clause as conditional on "its own measurement on the
shipped signal, with its own bound set before its code". This is that measurement. **It was built,
measured on both sides, and is not shipped**: the numbers are here, the code is not in the tree.

**The signal, narrower than §7.3's proxy.** §7.3 measured "a font the body text is not set in",
which is why its band reached 15.76%. What was built instead reads the font's own declaration and
nothing else: `/FontDescriptor /Flags` **ForceBold** (bit 19), or a `/BaseFont` name containing
`Bold`. No `/StemV` and no `/FontWeight` — both are numbers that would need a threshold nobody
measured. A line is bold when every run of it carrying text is, and the clause fires only where the
document's body is **not** itself bold, measured at the body's own size by characters, so a deck or
a form whose prose is bold withdraws the clause rather than reading every line as a heading.

**What it bought**, over opendataloader-bench's 200 documents, the harness's own evaluator: MHS
**0.3353 → 0.5198**, and the documents scoring zero **49 → 15**. NID did not move (0.8714 → 0.8711).
It is a real signal: it is exactly the signal those documents use, and they set their headings at
body size in bold.

**What it cost**, over the eleven documents whose authors declare headings, tree stripped, by
[`falsepos.py`](falsepos.py) unchanged — per-document readings in
[`falsepos-weight-refused.json`](falsepos-weight-refused.json):

| document | declared | fired | true | false | FP rate | recall |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| `irs-fw9` | 28 | 26 | 26 | 0 | 0.00% | 92.86% |
| `irs-form-1040-2025` | 24 | 23 | 22 | 1 | 0.43% | 91.67% |
| `nist-sp-800-53Ar5` | 61 | 78 | 26 | 52 | 0.06% | 42.62% |
| `nist-sp-800-53r5` | 389 | 39 | 10 | 29 | 0.13% | 2.57% |
| `nist-sp-800-207` | 57 | 27 | 9 | 18 | 0.96% | 15.79% |
| `nist-sp-800-37r2` | 957 | 353 | 55 | 298 | 3.76% | 5.75% |
| `nist-sp-800-171r3` | 180 | 372 | 169 | **203** | 4.98% | 93.89% |
| `cfpb-home-loan-toolkit` | 83 | 75 | 23 | 52 | **5.71%** | 27.71% |
| `nist-sp-800-161r1` | 454 | 1416 | 118 | **1297** | **10.15%** | 25.99% |
| `irs-f1040sd-2025` (counts only) | 9 | 3 | 1 | 2 | — | 11.11% |
| `nist-sp-800-218` (counts only) | 7 | 35 | 7 | **28** | — | 100.00% |

**Both bounds fail, and not narrowly.** The rate band over the nine bounded documents is
**0.00%..10.15%**, worst `nist-sp-800-161r1`, with `cfpb-home-loan-toolkit` also over at 5.71%
against §7.5's 5%. The count bound — no more false headings than the author declared — is breached
on three: `nist-sp-800-161r1` 1297 against 454, `nist-sp-800-171r3` 203 against 180, and
`nist-sp-800-218` 28 against 7, which is the document whose earlier breach of 10 the owner accepted.
The instrument's own verdict line reads `ALL BOUNDS: NOT MET`.

**Why it fails, which is the part worth keeping.** The clause is not weak — where weight means
*heading*, it is the best signal this rule has had: `irs-fw9` 92.86% recall at 0.00%,
`nist-sp-800-171r3` 93.89% at 4.98%. It collapses where a document uses weight for something else,
and the long NIST standards do exactly that: bold defined terms, bold table headers, bold inline
emphasis. **A signal that is excellent on four documents and unbounded on two is not a bounded
rule**, and §7.5's bound exists to say so before the code ships rather than after.

**What would reopen it.** A guard that withdraws the clause where weight is *common* in the
document, the way `body_is_bold` withdraws it where the body is bold — a share rather than a
majority. That is a new threshold, and it would need what `BODY_SHARE_DEN`'s 1/20 got: a measured
gap in the evidence to sit in, plus a re-run of both instruments. Nothing here sets one.

### 7.1 And the guard that would have saved it does not exist — measured 2026-09-20

§7 named what would reopen the clause: a guard that withdraws it where weight is *common*, the way
`body_is_bold` withdraws it where the body is bold. A share needs a gap in the evidence to sit in,
the way `BODY_SHARE_DEN`'s 1/20 was set from one. **There is no such gap.** Measured on the same
eleven documents, tree stripped, with the same build that produced §7's table — per-document
readings in [`bold-share.json`](bold-share.json):

| document | bold at body size | bold, all sizes | all-bold candidate lines | bounds |
| --- | ---: | ---: | ---: | --- |
| `irs-fw9` | 0.0% | 0.0% | 0.0% | ok |
| `irs-form-1040-2025` | 0.0% | 0.0% | 0.0% | ok |
| `irs-f1040sd-2025` | 0.0% | 0.0% | 0.0% | ok |
| `nist-sp-800-37r2` | 3.3% | 4.2% | 6.9% | ok |
| `nist-sp-800-207` | 3.6% | 5.7% | 6.3% | ok |
| `nist-sp-800-53Ar5` | 4.8% | **26.2%** | 7.8% | ok |
| `nist-sp-800-53r5` | **10.0%** | 14.8% | **17.5%** | ok |
| `cfpb-home-loan-toolkit` | **1.3%** | 7.4% | 11.5% | **breach** |
| `nist-sp-800-171r3` | 4.0% | 5.7% | 15.5% | **breach** |
| `nist-sp-800-218` | 4.1% | 11.6% | 5.4% | **breach** |
| `nist-sp-800-161r1` | 9.7% | 8.8% | 15.4% | **breach** |

**The two sets interleave on every metric.** `nist-sp-800-53r5` stays inside both bounds with more
bold than any breaching document — 10.0% at body size, 17.5% of its candidate lines — and
`cfpb-home-loan-toolkit` breaches with the least, 1.3%. `nist-sp-800-53Ar5` carries 26.2% bold
overall and is the second-best document in §7's table. No threshold on any of these three columns
separates the documents where the clause is bounded from the documents where it is not, so a
share-based guard is not a rule that could be set here; it would be a number chosen to fit four
documents and refuted by the fifth.

**Why the share cannot work, read off the same table.** How much bold a document contains is not
what decides whether bold means *heading* in it. `53Ar5` bolds a quarter of its text and the clause
stays bounded because those runs are not lines of their own; `cfpb` bolds almost nothing and
breaches because it declares only 83 headings, so a handful of bold captions exceeds the count
bound. The quantity is not the signal, and nothing measured here is.

**So S5 stays unbuilt**, now on two measurements rather than one: the clause itself is outside the
bound (§7), and the guard that would bound it has no gap to stand on (this section). Reopening it
needs evidence this repository does not have — a signal that separates a bold heading from bold
prose *within* a document, rather than a property of the document as a whole.

## 8. PI-C — the cross-page recurrence gate, refused on its own measurement (2026-09-22)

[`06-STEAL-REFUSE.md`](../../06-STEAL-REFUSE.md) row **PI-C** proposed a seventh clause, taken from
PageIndex's header detection: *a line whose normalized text appears on N or more distinct pages is
not an inferred heading*. Its motive is a real gap — `type-size-v2`'s only page-furniture exclusion
is `/Artifact` marked content, a **tagged**-PDF convention, and the rule fires only where a document
declares no structure, so the guard does not fire on the population the rule runs on. A running head
set at 1.20× body em fires on every page.

The clause is **subtractive**: it can only withhold a heading the rule already emitted, so it cannot
fabricate one, and §7.5's bar 1 is safe by construction. **Bar 2 is the whole question** — *"MHS
rises, and falls on no document"*, binding since §6's first measurement — and "falls on no document"
means the clause must withhold **zero** author-declared headings anywhere.

Measured with [`recurrence.py`](recurrence.py), which reuses [`falsepos.py`](falsepos.py)'s machinery
unchanged: each of the eleven §7.1.1 documents read twice from one file, the original carrying the
author's labels and a `/StructTreeRoot`-stripped copy carrying the shipped rule's verdict, joined
node by node under the same three guards. Data: [`recurrence.json`](recurrence.json).

### 8.1 The sweep

`w / tT` is *w lines withheld, of which t were author-declared headings*.

| N | withheld | **declared headings withheld** | documents breaching bar 2 | digits folded |
| ---: | ---: | ---: | ---: | --- |
| 2 | 71 | **14** | 3 | 78 / **19** declared |
| 3 | 12 | **4** | 1 | 12 / 4 |
| 4 | 12 | **4** | 1 | 12 / 4 |
| 5 | 5 | **4** | 1 | 5 / 4 |
| 10 | 1 | **0** | **0** | 1 / 0 |

**Only N=10 clears bar 2, and there the clause withholds one line across all eleven documents.** It
is safe exactly where it does nothing, and does work exactly where it destroys headings. A rule id
move costs `profile_sha256` and makes every artifact before and after non-comparable; one withheld
line does not buy that.

**Folding digits is worse, not better.** It takes N=2's breach from 14 declared headings to 19,
because numbered siblings collapse to one key and a whole run of real section headings goes with
them. The crude normalization is the better of the two, and both fail.

### 8.2 Why it fails, which is more useful than the number

At N=2 the population splits cleanly, and not by page count:

| | documents | shape |
| --- | ---: | --- |
| **pure gain** — withholds only false positives | **6** | `nist-sp-800-218` removes all 10 of its fired lines, every one a false positive; `nist-sp-800-161r1` 12 of 13; `nist-sp-800-53r5` 6, all false; also `-207`, `-53Ar5`, `cfpb-home-loan-toolkit` |
| **breach** — withholds real headings | **3** | `nist-sp-800-37r2` removes 7 declared of 22; `nist-sp-800-171r3` 6 of 10; `irs-fw9` 1 — and that document's rule is currently perfect, 26 fired against 26 declared |
| no effect | 2 | `irs-f1040sd-2025`, `irs-form-1040-2025` |

**The clause is strongly right where a document's false headings are running heads, and destructive
where its recurrent lines are genuinely repeated section headings.** What separates those two
populations is **position** — a running head sits in a margin band and a repeated section heading
does not — and position is the one signal decision #29's rider forbids this rule to read, enforced
by `headings.rs`'s `the_rule_reads_no_region_and_no_block`.

**That is the finding.** PageIndex's own detector agrees: `header_footer.py:296-298` gates on a
top-20%/bottom-20% band **first** and uses recurrence only to *confirm* candidates position already
selected. Its design is right for it. The half this engine is permitted to take is precisely the
half that does not work alone.

### 8.3 What would reopen it

Not a different N — the sweep covers the useful range and the failure is structural, not a tuning
miss. It reopens on **a signal that separates a running head from a repeated heading without reading
position**, which this repository does not have and this measurement does not suggest. The nearest
candidate — the document's own `/Artifact` marks — is the guard that already exists and is exactly
what these untagged documents do not carry.

The gap PI-C aimed at is therefore still open and still real, and §7.5's bars are why this is not
shipped rather than an argument that the gap does not matter.

## 9. `type-size-v3` — levels, and the bold clause with the signal §7.1 lacked (2026-10-03)

**Decision #38.** The owner chose "headings from more signals: boldness, isolation and numbering as
well as size". `type-size-v3` keeps `-v2`'s size clause unchanged, so every line `-v2` read as a
heading it reads as one, and adds three things:

- **Levels.** The sizes the headings are set in rank them, largest first; within one size, the depth
  of the heading's own section number (`2` above `2.1` above `2.1.1`). Levels 1 to 6 travel as
  `inferred_heading_level`, absent at level 1.
- **The bold clause, with isolation.** A line every run of which is bold, at the body em or larger,
  of 2 to 80 non-whitespace characters at least half of them letters, neither starting lower-case
  nor ending with a full stop, in a document whose body is not bold, is a heading **where the
  leading-gap cut put it in a block of its own**. That is §7.1's missing signal: bold prose runs on
  in its paragraph, and a bold heading stands apart. Where the cut declined on a page, nothing there
  stands apart.
- A bold heading is the level below the smallest heading size.

Same instrument, unchanged, over the same eleven documents; raw readings in
[`falsepos-v3.json`](falsepos-v3.json).

| document | declared | fired v2 → **v3** | right v2 → **v3** | false v2 → **v3** | FP rate **v3** | recall v2 → **v3** |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| irs-f1040sd-2025 *(counts only)* | 9 | 3 → **3** | 1 → **1** | 2 → **2** | 1.67% | 11.11% → **11.11%** |
| irs-fw9 | 28 | 26 → **26** | 26 → **26** | 0 → **0** | 0.00% | 92.86% → **92.86%** |
| nist-sp-800-218 *(counts only)* | 7 | 10 → **10** | 0 → **0** | 10 → **10** | 0.54% | 0.00% → **0.00%** |
| nist-sp-800-207 | 57 | 5 → **18** | 0 → **6** | 5 → **12** | 0.64% | 0.00% → **10.53%** |
| nist-sp-800-171r3 | 180 | 10 → **169** | 6 → **164** | 4 → **5** | 0.12% | 3.33% → **91.11%** |
| nist-sp-800-37r2 | 957 | 38 → **47** | 16 → **16** | 22 → **31** | 0.39% | 1.67% → **1.67%** |
| nist-sp-800-161r1 | 454 | 13 → **158** | 0 → **71** | 13 → **87** | 0.68% | 0.00% → **15.64%** |
| nist-sp-800-53Ar5 | 61 | 43 → **68** | 9 → **25** | 34 → **43** | 0.05% | 14.75% → **40.98%** |
| nist-sp-800-53r5 | 389 | 21 → **62** | 7 → **39** | 14 → **23** | 0.11% | 1.80% → **10.03%** |
| cfpb-home-loan-toolkit | 83 | 61 → **65** | 19 → **19** | 42 → **42** | **4.61%** | 22.89% → **22.89%** |
| irs-form-1040-2025 | 24 | 23 → **23** | 22 → **22** | 1 → **1** | 0.43% | 91.67% → **91.67%** |
| **all eleven** | | **253 → 649** | **106 → 389** | **147 → 256** | | |

**The rate bound: met**, 0.00%..4.61% over the nine, worst `cfpb-home-loan-toolkit`, as under `-v2`.
**The count bound: breached where it was breached before and nowhere else** — `nist-sp-800-218`, 10
false against 7 declared, its own title, which the owner accepted for `-v2` on 2026-09-18; `-v3`
adds none there. Right headings rise 3.7×, false ones 1.7×, and precision against the authors' tags
rises from 42% to 60%.

**Why it holds where §7's clause did not.** The same documents that broke §7 are bounded here:
`nist-sp-800-161r1` 1,297 false headings under §7, 87 now; `nist-sp-800-171r3` 203 under §7, 5 now,
with 164 of its 180 declared headings found. Bold defined terms, bold table headers and bold inline
emphasis are not lines of their own in a block of their own.

**A looser isolation was measured and not taken**: a bold line whose block continues into another
bold line — a heading wrapped onto two lines, or a caption. It found one more right heading on five
documents and 66 more false ones, 56 of them on `nist-sp-800-161r1`, and on opendataloader-bench it
read a two-line bold table caption as half a heading. Half of either as a heading is worse than none.

**Numbering moves no verdict**, only levels, so it needs no row here; it is tested beside the rule.

### 9.1 On the benches

**opendataloader-bench, the harness's own evaluator** (`score.py`): MHS **0.3779 → 0.4703** over
the 107 documents whose ground truth holds a heading, median 0.1630 → 0.4859, non-zero on 58 → 74;
NID 0.8793 and TEDS 0.1728 unchanged. **19 documents rose and one fell, so §7.5's bar 2 — "MHS
rises, and falls on no document" — is breached on one document**: `01030000000121`, 0.9527 →
0.5742, where a bold `Restriction Enzyme Digest Prep (switch to the 1- 20-μL micropipette):` set
in a block of its own is read as a heading its ground truth does not hold. A colon ends a label in
ParseBench's ground truth (`Population:` is a title there), so no clause refusing a colon was built
for one document. Whether that one fall is accepted is the owner's call, as §7.5 reserves.
**Amended 2026-10-04: accepted by the owner** (decision #39).

**ParseBench** (`docs/measurements/parsebench/`), at `4913f25` and with `type-size-v3`:
semantic formatting **0.3487 → 0.3502** — title hierarchy 0.3123 → 0.3173, the `is_title` checks
unchanged at 0.3638 — and visual grounding 0.2200 → 0.2224, where a bold heading now carries the
label `Section-header`. Content faithfulness 0.6622 → 0.6619. Most hierarchy edges still failing
on depth join two bold lines neither of which stands apart: 70 of 88, many on pages where the
leading-gap cut declined and nothing can stand apart. A heading set on two lines is still two
lines, which is what most of the remaining `is_title` misses are; that is the paragraph slice's,
not this rule's.

## 10. `type-size-v4` — the numbered bold line (2026-10-04)

On opendataloader-bench, after `-v3`, 34 of the ground truth's 193 headings were bold lines `-v3`
did not read, most of them numbered — `3.1. Status of Business Operations`, `7.1. Free Vortex` —
and set a leading over their text, so no leading-gap block holds them alone; 16 more sit just under
the 1.20× size cut and 31 run across two lines.

**Judging every bold line by the spacing was measured first, and refused.** With "stands apart"
read off the layout-unit rule's geometry — the nearest measured lines above and below do not
continue it — right headings rose 389 → 833 but false ones 256 → 884, and both bounds broke:
`nist-sp-800-171r3` 5 false headings → 203 (5.02%, and over its 180 declared), every `DISCUSSION`
and `REFERENCES` label its producer tagged `/P`; `nist-sp-800-218` 10 → 18. Readers call those
labels headings, as they do `-218`'s title, but the bound is the bound.

**What ships adds only the numbered bold line**: one opening with a section number (`3.1.`,
`IV.`) stands apart with room above it alone — more than half its height of space, or no overlap
across. Every other bold line still needs a leading-gap block of its own. Raw readings in
[`falsepos-v4.json`](falsepos-v4.json).

| document | declared | right v3 → **v4** | false v3 → **v4** | FP rate **v4** | recall v3 → **v4** |
| --- | ---: | ---: | ---: | ---: | ---: |
| irs-f1040sd-2025 | 9 | 1 → **1** | 2 → **2** | 1.67% | 11.11% → **11.11%** |
| irs-fw9 | 28 | 26 → **26** | 0 → **0** | 0.00% | 92.86% → **92.86%** |
| nist-sp-800-218 | 7 | 0 → **2** | 10 → **10** | 0.54% | 0.00% → **28.57%** |
| nist-sp-800-207 | 57 | 6 → **7** | 12 → **12** | 0.64% | 10.53% → **12.28%** |
| nist-sp-800-171r3 | 180 | 164 → **168** | 5 → **5** | 0.12% | 91.11% → **93.33%** |
| nist-sp-800-37r2 | 957 | 16 → **35** | 31 → **32** | 0.40% | 1.67% → **3.66%** |
| nist-sp-800-161r1 | 454 | 71 → **92** | 87 → **88** | 0.69% | 15.64% → **20.26%** |
| nist-sp-800-53Ar5 | 61 | 25 → **40** | 43 → **43** | 0.05% | 40.98% → **65.57%** |
| nist-sp-800-53r5 | 389 | 39 → **52** | 23 → **23** | 0.11% | 10.03% → **13.37%** |
| cfpb-home-loan-toolkit | 83 | 19 → **19** | 42 → **42** | 4.61% | 22.89% → **22.89%** |
| irs-form-1040-2025 | 24 | 22 → **22** | 1 → **1** | 0.43% | 91.67% → **91.67%** |

**Both bounds stand where they stood**: the rate band over the nine is 0.00%..4.61%, worst
`cfpb-home-loan-toolkit`, and the count bound is breached only by `nist-sp-800-218`'s title, 10
against 7, as the owner accepted for `-v2`. Right headings **389 → 464**, false ones **256 → 258**.

**The instrument's join changed with it.** `whitespace-tracks-v2` runs only where no structure is
declared, so a tree-stripped copy may now infer a table its tagged original does not, and read the
table's runs as one atom in reading order. `falsepos.py` therefore pairs the two extracts by where
each run sits — page, origin, text, the n-th of any repeats — instead of by node order, and still
refuses a pair it cannot complete. Line counts move by a fraction of a percent where a stripped
copy's table moved a run's band; §9's `-v3` readings were taken under the old join.

**opendataloader-bench**: MHS 0.4712 → **0.5398**, non-zero on 74 → 84 of 107, 12 documents rose and
one fell — `01030000000037`, 0.6698 → 0.6050, where the new `3.1.` heading is right and a figure
caption the size clause reads as a heading shares its hierarchy. NID 0.8849 → 0.8851, TEDS unchanged.
§7.5's bar 2 is breached on that document, as on `01030000000121` under `-v3`; both are the owner's
call. **Amended 2026-10-04: both accepted by the owner** (decision #39), with a third measured the
same day: under the heading joins of `markdown-blocks-v12`, `01030000000181` 0.0856 → 0.0576.

**ParseBench**: overall unchanged at 33.11. Visual grounding 0.4030 → 0.4034 and title hierarchy
0.3173 → 0.3174, but content faithfulness 0.6627 → 0.6623 over six pages, each one where a section
number and its title share a baseline (`2.3 Foreign currency translation`) and become `##` lines
the content scorer marks down from the bold lines they were. The rule's gain is on the corpora whose
ground truth names headings, not on this one.


## 11. `type-size-v5` — the label tier, counted apart (2026-10-05)

On ParseBench's visual-grounding pages, 1,416 of the elements its ground truth calls section headers
were read as text, and 850 of them are bold lines at the body size set tight over the lines they
name — `Contact person:`, `Loan terms`, `Audience` — which `-v4`'s bold clause leaves alone because
they do not stand apart. Reading them as `#` headings was measured first and broke both bounds and an
opendataloader-bench document's hierarchy (`01030000000117` MHS 0.8758 → 0.4581, a list's bold item
labels read as its headings). Reading them as **labels** — level 7, below every ranked level, written
by both projections as the bold line they are — left the `#` headings untouched.

**The rule**: a line the bold clause would read but for standing apart, of at most 60 characters,
whose text no three lines of the document share, is a label. Raw readings in this tree's
`falsepos.py` output, which since decision #47 counts the two tiers apart on the same lines:

| document | declared | `#` right | `#` false | `#` FP rate | labels | labels right | labels against the tags |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| irs-f1040sd-2025 | 9 | 1 | 2 | 1.67% | 5 | 5 | 0 |
| irs-fw9 | 28 | 26 | 0 | 0.00% | 9 | 0 | 9 |
| nist-sp-800-218 | 7 | 2 | 10 | 0.54% | 16 | 5 | 11 |
| nist-sp-800-207 | 57 | 7 | 12 | 0.64% | 6 | 2 | 4 |
| nist-sp-800-171r3 | 180 | 168 | 5 | 0.12% | 5 | 1 | 4 |
| nist-sp-800-37r2 | 957 | 35 | 32 | 0.40% | 130 | 12 | 118 |
| nist-sp-800-161r1 | 454 | 93 | 84 | 0.66% | 166 | 24 | 142 |
| nist-sp-800-53Ar5 | 61 | 40 | 38 | 0.05% | 24 | 9 | 15 |
| nist-sp-800-53r5 | 389 | 52 | 22 | 0.10% | 340 | 314 | 26 |
| cfpb-home-loan-toolkit | 83 | 19 | 42 | 4.61% | 16 | 2 | 10 |
| irs-form-1040-2025 | 24 | 22 | 1 | 0.43% | 2 | 1 | 1 |

**The `#` headings are where `-v4` and `page-observations-v4` left them**: the rate band over the
nine is 0.00%..4.61%, worst `cfpb-home-loan-toolkit`, and the count bound is breached only by
`nist-sp-800-218`'s title, 10 against 7, as the owner accepted for `-v2`. **The label tier** fires on
719 lines: 375 the author tagged as headings, 340 against the tags, 4 untagged. Read line by line on
the two documents the first prototype breached, every label counted against the tags is a section
label its producer tagged `/P`, or on `nist-sp-800-218` twice a contents entry — `Abstract`,
`Audience`, `Note to Readers`, `Table of Contents` there; `Loan terms`, `Escrow`, `Finance Charge` on
`cfpb-home-loan-toolkit`. **The owner amended
`docs/28-HEADINGS-SCOPE.md` §7.5 on 2026-10-05** (decision #47): its bars hold the headings written
with `#`, and the label tier is reported beside them, as here.

**opendataloader-bench**: all 200 Markdown files byte-identical — a label was already a bold line
there. **ParseBench**: see `docs/measurements/parsebench/README.md`.

**Since decision #48 (2026-10-06)** a label its column wrapped — the second line starting where the
first does, its first word too wide for the room the first leaves within the text the label heads —
is written on one line by both projections; nothing in the record moves, so the bounds above stand.
**Measured beside it and not used:** a body size read from running text — the size most lines of
40 characters or more are set in. Taken wherever ten such lines exist, it read 500 false headings
on `nist-sp-800-218` and 4,480 on `nist-sp-800-53Ar5`, where small type runs the long lines; taken
only where the larger common size sets fewer than ten of them, the `#` tier and the label tier read
here exactly as above, but opendataloader-bench `01030000000199` and `-200` read chart values and
table lines as headings (MHS 0.5481 -> 0.5438).

## 12. `type-size-v6` — a bold body set as display type (2026-10-07)

On ParseBench's visual-grounding pages, 276 of the elements its ground truth calls section headers
and we read as text sit on documents whose body em is a size set mostly bold: a statement opening the
page, set larger than its text and running on ten lines or more — `The purpose of this Report is to
provide…` on `Marico_Annual_Report_FY24` p4 — is the largest common size, and set mostly bold it
closes the bold clause's guard, so the labels of the text below it went unread (`Reporting Period`,
`Restatements`). 149 more are bold lines set below such a body em.

**The rule**: where the body em is a size set mostly bold, the bold clause and the label tier read
against the largest common size not set mostly bold, and the guard asks that size; where every
common size is set mostly bold — a deck whose prose is bold — the clause withdraws as before. The
size clause and the ranks still read the body em, so no line is a heading by its size that `-v5` did
not read as one.

**The bounds cannot see it.** On none of the eleven documents is the body em a size set mostly bold
beside a common size set in a regular weight, so `falsepos.py` reads exactly what §11 reads, line
for line, on both tiers — which says nothing for or against the rule. Its false headings were
measured on ParseBench's ground truth instead: of the elements whose verdict moved, 281 section
headers are now read as headings and 39 text elements are read as headings they are not — slide
decks' bold names over their job titles, bold claims — and 38 text elements lose their box, 26 of
them where a new label now covers part of the paragraph it heads. On opendataloader-bench
`01030000000200`, whose body is such a size, seven bold lines standing apart (`Service Stage`,
`1. Project creation`, `Explanation`, `Expected Benefit`) become headings and its MHS falls 0.4082 →
0.1134, the document §11's running-text variant also moved. The owner shipped it with that trade (decision #50).

**Measured beside it and not used:** the text's size as the body for every clause, the size clause
included — the same grounding, but nine pages fell where five do, a content page fell 0.049
(`text_dense__underline`), and the same opendataloader-bench document fell to 0.0575, the size
clause reading lines set larger than the text as headings.

## 13. `type-size-v7` — a weight heavier than the text (2026-10-11)

On ParseBench's visual-grounding pages, 320 of the elements its ground truth calls section headers
and we read as text are short lines — 60 characters at most — set within 15% of the text's size and
mostly in no bold face. 258 of them are set in a face other than the text's, and the commonest pairs
are the text's own family a weight heavier: `NewFrank-Medium` over `NewFrank-Light` (38),
`Graphik-Medium` over `Graphik-Regular` (24), `Lato-Medium` over `Lato-Regular` (17),
`RobotoCondensed-Regular` over `RobotoCondensed-Light` (14). The bold clause reads a face bold only
from a weight class of 600 (`page-observations-v4`), so a Medium heading over Light text stood out
to a reader and not to the rule.

**The rule**: each font's weight class is read — its descriptor's `/FontWeight`, else its embedded
program's `OS/2` class, else a weight word in the `/BaseFont`'s style, after its last `-` or `,`
(`-Medium` 500, URW's `-Medi` 500, `,Bold` 700) — and a run whose class, to the nearest hundred, is
one or more above the class most of its page's characters are set in counts as bold for the bold
clause and the label tier. The run's own `bold` does not move, so the projections emphasise only a
face its font calls bold, and the class is never on the wire. A heading set in the text's own
weight — an italic, a second family of the same class — stays unread.

**The bounds**: the `#` headings read as under `-v6` on all eleven documents, line for line. The
label tier fires on 20 more lines, every one on `cfpb-home-loan-toolkit` (16 → 36), 12 of them
against its tags (10 → 22); over the eleven, fired 719 → 739, right 375 → 375, against the author's
tags 340 → 352. Against ParseBench's ground truth, of the elements whose verdict moved: 199 section
headers now read as headings (185 we read as text, 14 we had not placed); 49 text elements read as
headings they are not — a report's navigation tabs set in its heading face (`A year in review`,
`Appendix` on `giv-2024-integrated-report`), a company's values listed a weight up
(`FedEx_2025_CR_Report` p32), a key figure's lead-in; and 16 text elements that passed lose the
item that placed them. On opendataloader-bench MHS rises 0.5457 → 0.5854, six documents up and none
down. The owner shipped it with the label tier's trade (decision #64).

**Measured beside it and not used:** the heavier weight read only where a line stands apart, the
label tier as under `-v6` — both tiers of the bounds identical to `-v6`'s, but visual grounding
0.5389 (19 pages up and 4 down) against 0.5435 (43 up and 18 down).

## 14. `type-size-v7`, folded — a heading holds thirty words at most (2026-10-18)

On ParseBench's visual-grounding pages, 0.0038 of the score is lost to units we read as headings
that its ground truth labels text and that run past twenty words — a report's opening statement, a
lede, set in display type.

**The rule**: a unit of heading lines past thirty words, its words counted as the layout units read
its lines (`units::spaced`: a word gap the page set by moving its pen counts as one, so a heading set
letter by letter is one word), is a lede, and its lines are read as text: their runs lose
`inferred_heading`, and `headings-inferred-from-type` counts only the lines still read as headings,
naming the ones read as text. Only where layout units are read, so where the document declares no
author structure.

**The bounds**: every document reads as before, line for line, but `cfpb-home-loan-toolkit`, whose
`#` headings fire on 65 -> **61** lines, right 19 -> **19**, false 42 -> **38** (FP rate 4.61% ->
**4.17%**, recall unchanged at 22.89%), and whose label tier fires on six lines fewer, every one
against its tags; over the eleven the label tier fires 739 -> **733**, right 375 -> **375**, against
the author's tags 352 -> **346**. The rate bound is met, 0.00%..4.17% over the nine, worst
`cfpb-home-loan-toolkit`; the count bound is breached where it was before and nowhere else.

**Why thirty, not twenty.** At twenty words visual grounding rose further, 0.5582 -> 0.5615 (30 up,
1 down), but ParseBench's formatting pages read a news deck or a pull quote as a title, and four of
them fell — `text_dense__topofthenews` 0.94 -> 0.83 for a 28-word quote, `text_dense__leaflet`, El
País's 21-word deck, `chinese3` — every one of 21 to 28 words. At thirty: grounding 0.5582 ->
**0.5606**, 19 pages up and none down, and nothing else moves on any page. On opendataloader-bench
NID one document up and none down; TEDS and MHS unchanged.

**Measured beside it and not used:** a heading inside a figure region read as text. The ground truth
calls many infographic labels section headers: grounding 0.5546, 32 pages up and 50 down.

## 15. `type-size-v8` — labels heading recurring sections head a document nothing else heads (2026-11-14)

opendataloader-bench's heading score reads a document whose ground truth holds a heading and whose
Markdown holds none as **0**. Read class by class — every ground-truth heading matched to the line
we write, every `#` line we write matched back, each class patched into the Markdown alone and
rescored with the harness's own evaluator — the losses at `-v7` (MHS 0.5903 over 107 documents, 193
headings) were: a heading written as a **bold line**, 33 headings on 21 documents, worth +0.118 if
written with `#` — 25 of them label-tier lines; a heading **split** over several lines or blocks, 29
on 24 documents, +0.093 (§16); false headings, 52 on 21 documents, +0.040; a heading written as a
plain line, 5, +0.009; text not read at all, 8. A wrong level costs nothing: the evaluator reads
every level as one. **18 of the 107 documents scored 0, and 15 of those had their heading as a
label**: the label tier is level 7, below every ranked level, and where nothing in the document
ranks, nothing was written as a heading at all.

**The rule**: where the document declares no author structure and none of its lines ranks — none
set large, none bold standing apart — a label is level 1 where it heads a section: the last inked
run before it in reading order is not bold; the next inked run is in no bold and does not run in
along the label's line a little off its baseline; the next line below that is in no bold either;
and another label of the document does the same in the same font at the same size. Every other
label stays at level 7, and a document with one ranked line, or a tag tree, reads as under `-v7`.

**How it got there, step by step** (opendataloader-bench MHS / NID; the review's made-up probes —
forms, an invoice's key-value row and `Bill To` blocks, a resume's contact labels, a signature
line, a caption, a page number, a bold line inside a paragraph, a definition list — counted as the
probes that gain a `#` line they should not):

| form | MHS | NID | false `#` probes |
| --- | ---: | ---: | ---: |
| `-v7`, with §16's joins | 0.6285 | 0.8921 | 0 |
| every label where nothing ranks (simulated on the Markdown: 0.6639 alone) | — | — | — |
| a label with no label just before or after | 0.7197 | 0.8923 | — |
| … untagged only, last run before it not bold, no run-in | 0.7163 | 0.8923 | 14 |
| … the next run not bold (rather than no label) | 0.7111 | 0.8923 | 12 |
| … heading two lines of text in no bold | 0.7024 | 0.8922 | 12 |
| **… recurring: two such labels set alike** (shipped) | **0.6378** | **0.8922** | **0** |

**The recurrence clause costs 0.065 MHS, and it is the one that removes every false heading.** A
document whose one heading is a label over its text — a single section's title — reads exactly
like a form's `Total` over its value and body, a resume's `EXPERIENCE`, a page's `Schedule B`, or a
caption: nothing in the type tells them apart. A section title recurs; those do not. The owner's
standing rule is that a false heading in a form, an invoice or a resume costs a user more than a
missed one on the bench.

**Measured and refused before that.** Every label of such a document: the bench's MHS higher
(0.6639, simulated on the Markdown), but five ParseBench formatting pages fell — a label set on two
lines, an article's number over its title, stacked field captions, a list of names in three
languages, became one `#` line run together, which no title rule matches — and eleven content pages
fell. Every label of every document, ranked or not, simulated on the Markdown: nine bench documents
fell, a list's bold item labels read as headings under a real one. Labels on a tagged document
whose tree tags no heading, and a bold line inside a bold passage, cost three ParseBench content
pages (two tagged, one bold passage).

**The bounds**: the eleven documents of §7.1.1 each rank headings, so neither tier moves on any of
them, tree kept or stripped.

## 16. A heading set a marked-content sequence to a word (decision #141, 2026-11-14)

143 of opendataloader-bench's 200 documents carry runs in marked-content sequences no structure tree
cites (`pdf_mcid`). Both projections join a run of another sequence only through `sequence_join`,
whose line clause asks for a tagged parent, and the unit joins an untagged page's heading takes —
its next line, its section number's title, its words set apart on one line — are off wherever any
sequence is declared. A producer that opens a sequence at each word therefore wrote a heading's
number and each of its words as a `#` line of its own, though the heading rule read one line and
the units rule one unit; a heading set on two lines, each line a sequence, was two `#` lines.

**The rule** (folded into `markdown-blocks-v14` / `html-blocks-v14`, unreleased): two runs read as
headings or labels, neither cited by a tree — a bare `pdf_mcid`, or no locator — join by those unit
clauses across their sequences. A run a tree cites joins only as the tree says, as before. Body
text keeps its blocks. The heading rule and the bounds are untouched: the representation does not
change.

**Measured** (strict comparison, any change counted): `#141` alone, MHS 0.5903 -> 0.6285,
16 documents up and none down; NID 0.8918 -> 0.8921, 26 up and none down; TEDS unchanged; ParseBench
formatting and content unchanged on every page. With `type-size-v8`: MHS **0.6378**, 17 up
and none down; NID 0.8922, 27 up and none down; overall 0.8005 -> 0.8134; ParseBench formatting,
content and layout unchanged on every page; the gate documents' Markdown byte-identical, and on
their tree-stripped copies only this section's joins move (a title set on two lines, a section
number and its title, two bold cells side by side).

## 17. `type-size-v8`, folded — one label heads a document nothing else heads (decision #159, 2026-11-20)

§15's recurrence clause left every document whose one section title is a label with no heading at
all: on b3030f8, 17 of opendataloader-bench's 107 documents whose ground truth holds a heading had
no `#` line, nearly all of them a bold line over prose (`PRICE AND THE PLACEBO EFFECT`,
`IMPLEMENTATION`, `4.3.2 Alignment Tuning`), and MHS scores such a document 0.

**The rule** (folded into `type-size-v8`, unreleased): where the document declares no author
structure, no line ranks and no label's font and size recur as §15 asks, the first label that heads
a section as §15 reads it is level 1 alone, where it also heads a paragraph — the text after it opens
in no lower-case letter (a bold phrase inside a paragraph runs on in one), and the line below that
text is no farther from it than it is from the label (a value over the text after it is no
paragraph) — and names no figure or table (`Figure 3.3.`, `Fig. 2`, `Table 2:`; `Table of Contents`
is no caption). The caption test reads the label's runs run together, since a page may draw a line a
glyph to a run.

**How it got there** (opendataloader-bench, over b3030f8):

| form | overall | MHS | docs with a GT heading changed | changed docs whose GT has none |
| --- | ---: | ---: | ---: | ---: |
| b3030f8 | 0.8126 | 0.6372 | — | — |
| first label alone, no guards | 0.8284 | 0.6991 | 8 (8 up) | 4 |
| + no caption, + heads a paragraph (shipped) | **0.8288** | **0.7006** | 8 (8 up) | **0** |
| simulated on the Markdown: first bold line, next line not bold | 0.8337 | 0.7268 | 13 | 8 |

The four false headings the first form wrote were figure captions; the paragraph clause changed no
probe and no false heading but picked a later, real section title on one document (MHS 0.29 ->
0.45). With decision #158's `--unstyled`: overall **0.8351**, 7th of 13.

**The trade the owner took** ("Ship both"): §15's made-up probes — forms, an invoice, a resume —
were clean under the recurrence clause; under this rule 10 of their 40 gain a `#` line: a form's
`Total` over its value and body, an invoice's `Invoice No` and `Due date`, `Bill To` and `Ship To`
blocks, a signature line's caption, a list's bold term, a resume's `EXPERIENCE`, a bold line wrapped
over its sentence, `Schedule B` and `Scope` over their text. Each is one label over text in a
document nothing else heads, and §15's sentence still holds: nothing in the type tells it from a
section's title.

**Elsewhere**: ParseBench, with and without `--ocr`, no page down and one formatting page up
(`text_simple__minutes2` 0.917 -> 1.0); the Markdown of 58 of its pages changed, most a real section
or chart title (`Selected Consolidated Financial Data`, `NOTE 16: OTHER COMPREHENSIVE INCOME`), some
a form-like line (`Protection Class`, `Rate`). ParseBench-2: 141 pages' Markdown changed, formatting
71.36 -> 71.39, nothing else moved. The bounds' eleven documents, tree kept or stripped, read as
under §15, line for line; the gate's four tree-stripped documents give byte-identical Markdown; the
private set's 250 runs and its resume set are unchanged.

**Second and third reviews (2026-11-21, before the merge).** The paragraph test compared signed
distances, so a raised mark on the value's own line or the next column's top passed as the line
below and `Total` over a value became `#`: it now takes the next line after the text in reading
order — the first run off the text's line by half the label's gap — and asks that it stand below.
The caption test now reads Roman numerals (one letter only as `I`, `V` or `X`, none after
`Exhibit`, so `EXHIBIT C` keeps its `#`), a letter before a number (`S1`, `A.2`), `Figure:`,
`Scheme`, `Algorithm`, `Plate`, `Listing` and five other languages' words, and a caption drawn a
word to a run. opendataloader-bench reads exactly as above (0.8288, and 0.8351 with `--unstyled`);
the made-up probes are the same ten.

---

## Appendix, 2026-11-27 — a line is keyed by its `origin_y`, and on a page set in columns that is wrong

Measured while censusing why opendataloader-bench's MHS (0.7146) trails the mix DocuShell runs in
production (0.7628). **Recorded here and deliberately not landed**; see the end of this appendix.

`page_heading_lines`' own documentation says a line is `markdown.rs`'s `LineKey`, which is asked of
the *next* node in reading order. It keyed a `BTreeMap` instead, so **every run a page drew at one
`origin_y` was one line**, whatever column it sat in. On a page set in two columns a heading is
therefore one line with the prose beside it: the line is not all bold, it runs to about twice a
column's width, and neither the bold clause nor `type-size-v8`'s label tier can read it. **17 of
the 19 documents whose heading is written as a bold line carry no `region` at all**, so the
grouping had nothing to separate the columns by.

The asymmetry this explains, which looked inexplicable from the scores alone: `01030000000189`'s
one heading, `4.3.2 Alignment Tuning`, scores **MHS 0.0000**, while **the same style on
`01030000000188` scores 0.9684**. Instrumenting `Levels::of` settles it — on 189 not one candidate
line reports `all_bold`, and candidate lines run to 100 characters on a page whose columns hold
about 45; on 188 three such lines exist. The difference between the two documents is column
alignment and nothing else.

**Repaired and measured on a branch** (`extract.rs`'s group-by replaced by a sequential walk over
reading order), beside two other heading changes — a caption ranking nowhere, and a two-character
floor on the size clause with a one-digit exception for a ground truth that opens `# 2`:

| | MHS | NID | TEDS | overall | false headings |
| --- | ---: | ---: | ---: | ---: | --- |
| before | 0.714550 | 0.898657 | 0.666615 | 0.837259 | 40 on 20 documents |
| after | **0.731960** | 0.898703 | 0.666615 | 0.840460 | **34 on 14 documents** |

189 goes 0.0000 -> 0.9684 and 146 goes 0.0000 -> 0.2450. All twenty of the review's made-up probes
produce Markdown **byte-identical** to the build before the change, so the ten that misfire are the
same ten and no eleventh joined them. TEDS is identical at every step.

**Why it is not landed.** Three of the 107 documents score lower after it — `01030000000036`
0.4350 -> 0.0000 (its only ranked line *was* its caption, and its real heading is a bold line set
below the body em, which no clause reads), `01030000000007` 0.5121 -> 0.4348 (a false `# T` is
correctly removed and the metric preferred it), and `01030000000185` 0.3988 -> 0.3221. The owner's
standing bar for this work is that no document may fall on any dimension, and they confirmed it
after being shown the measurement below.

**That bar excludes the ground truth itself**, which is the useful part of this appendix. Patching
the prediction to write *exactly* the 25 headings the ground truth names and nothing else gives
**MHS 17 up and 2 down** (036 0.4350 -> 0.3841, 163 0.3906 -> 0.3706) and NID 18 up, 1 down. Two
properties of the metrics cause it: MHS scores a document that writes no `#` line as 0, and a tree
edit distance is not monotone in the number of correct headings; NID counts a `#` marker and the
block break around it as text. So on this corpus no heading change can both raise the mean and
leave every document where it was — not even a perfect one.

---

## 18. `type-size-v9` — two of the appendix's three changes, landed (decision #187, 2026-12-03)

The appendix above measured three changes together and refused all three, because three of the 107
scored documents fell. **Separated, two of them fall on nothing but a metric artifact**, and those
two are what ships. Measured on the tree of `8dda0a0`, release builds both sides.

### What the separation shows

Each line is the same opendataloader-bench run, 200 documents, scored with the harness's own
evaluators; the per-document comparison is against the commit before, dimension by dimension.

| | overall | NID | TEDS | MHS | documents down |
| --- | ---: | ---: | ---: | ---: | --- |
| `8dda0a0`, the baseline | 0.837265 | 0.898662 | 0.666615 | 0.714550 | — |
| the line repair alone | 0.837947 | 0.898655 | 0.666615 | 0.720896 | **3** — 079, 080, 185 |
| + a flat two-character floor | 0.839021 | 0.898677 | 0.666615 | 0.724870 | **2** — 007, 185 |
| + the body em held on the baseline | 0.839213 | 0.898677 | 0.666615 | 0.725587 | **1** — 007 |
| the floor replaced by the type test → **shipped** | **0.839213** | 0.898677 | 0.666615 | **0.725587** | **1** — 007 |
| the appendix's bundle, for reference | 0.840460 | 0.898703 | 0.666615 | 0.731960 | 3 — 007, 036, 185 |

**The last two rows are identical on this corpus and that is the point**: replacing the character
floor with a type test costs nothing here and recovers five headings on ParseBench-2 that the floor
was deleting. See "the floor was wrong" below.

Three findings, each one the reason a change is in or out.

**The caption narrowing is out.** It is the whole of `01030000000036`'s fall: its only ranked line
*was* its caption, and one ranked line keeps every label at level 7, so narrowing it left the
document writing no `#` at all. It raises the mean and costs a document, which the standing bar on
this work forbids, so it stays refused and unbuilt. `OPEN-WORK.md` §4 carries it as a decision the owner has not been asked for.

**A one-character test is in, because the line repair needs one.** `01030000000079`'s `I` and
`01030000000080`'s `T` are drop caps at the head of a column: under the old grouping the body text
beside them held the line's minimum em down, and the moment a line stopped being the whole baseline
each letter became the document's level 1. Untested, the repair costs those two documents
0.685 → 0.457 and 0.561 → 0.331. **But counting characters is the wrong test — see below.**

**The body em's line count stays keyed by the baseline, and that is what retires `01030000000185`'s
fall.** `EmTally` counts, per size, the lines a size runs on, and `body_em` takes the largest size
holding a twentieth of the characters **and running on at least `BODY_MIN_LINES` = 10** of them.
Splitting a two-column baseline in two roughly doubles every size's line count, so a size that ran
on fewer than ten lines reaches ten and becomes the body — and on 185, a two-column paper, 11.96pt
does exactly that, which lifts the cut above the 14.35pt title and demotes it to a label. Instrumented
run by run: the title's sixteen runs go level 2 → 7, `Abstract` gains a level-7 verdict it did not
have, and `1 Introduction` goes 3 → 2. **The repair is about which runs form a candidate line; the
reference those lines are judged against is a separately calibrated rule, and ten was calibrated
against the baseline count.** Moving it is a decision of its own and is not taken here.

### The one document that falls, and why it is a metric artifact and not a loss

`01030000000007` MHS **0.512073 → 0.434772**, and its NID rises 0.984893 → 0.985613.

| | what the engine writes |
| --- | --- |
| ground truth | `# Narratives in Chuj`, `# Introduction to the Texts` |
| before | `## Narratives in Chuj`, `# T` |
| after | `# Narratives in Chuj` |

Before, the document's real heading was written at level 2 because a one-letter drop cap held
level 1 above it. After, it is written at level 1 — the ground truth's own level, with the ground
truth's own text — and the drop cap is gone. The output moved strictly towards the ground truth on
both the text and the level, and the tree edit distance preferred two nodes with one of them wrong
to one node that is right. This is the non-monotonicity the appendix above measured directly: given
the ground truth's exact 25 headings and nothing else, MHS still puts 2 documents down.

### Everything else that was measured

- **Public corpora, 7,670 documents**: 792 change — ParseBench-2 492, ParseBench v1 216, the
  page-image corpus 78, opendataloader-bench 5, one sample. 66 are refused identically on both
  sides. The reach is wide because the grouping changes on every page set in columns, which is why
  the per-document bar matters more here than on a change of a few dozen documents.
- **The private corpus, 201 documents**: 12 change — 8 documents and 4 resumes. All 12 keep their
  **own text byte for byte**: the anchor map's `source` bytes are identical, and the emitted and
  dropped character counters are identical on every one, so only Markdown syntax moved. The 5
  documents refused are refused identically on both sides.
- **`elements` moves**, on 693 of the public 7,670 and 10 of the private 201, and its rule id does
  **not**: `ELEMENTS_RULE_V3`'s own contract says a change to a reader rule it reads — the layout
  units, the furniture, **the headings**, the figures — moves the record's `profile_sha256` instead,
  and that is what moves. `markdown_rule` and `html_rule` do not move either, for the same reason:
  nothing in either projection changed.
- **ParseBench v1**, 2,553 examples: every dimension's rule pass rate up or unmoved — `chart`
  0.17299 and `table`'s record match 0.52614 unmoved, `layout` 0.76816 → 0.76851, `text_content`
  0.65860 → 0.65861, `text_formatting` 0.45263 → **0.45312** — with **30 pages down against 55 up**,
  worst `Official Statement_2025_0_p88` −0.1111 on layout. `text_formatting`'s composites rise with
  its headline: title accuracy 0.483799 → 0.484994, semantic formatting 0.516439 → 0.516985, title
  hierarchy 0.456489 → 0.458144 — **all three of which the refused floor pushed down**. What dips is
  `text_content`'s faithfulness (0.675069 → 0.675001), text correctness (0.708288 → 0.708110) and
  bag-of-digits (0.736051 → 0.734785), and three of layout's detection metrics: splitting lines
  raises the prediction count, so `precision_Text` goes 0.405302 → 0.403449 while `recall_Section`
  climbs 0.576363 → **0.592203**. The rises are the multi-column set by name
  (`text_multicolumns__2colmercedes` +0.1333, `__4c` +0.0400, `__paper2` +0.0312), which is the
  population this repair is about.
- **ParseBench-2**, 4,317 examples over 13 subsets: overall 0.547004 → **0.547083**; `formatting`
  0.713699 → 0.714186 and `forms` 0.684852 → 0.684943 up, `layout` 0.617549 → 0.617441 down,
  `text`, `tables` and `charts` unmoved. 55 examples lose a metric against 72 that gain one, and 21
  subset aggregates fall against 26 that rise. Worst single falls
  `fillable_forms/sfn01059__p1` 0.5714 → 0.0000 on `form_kv_md_id_f1_lenient`,
  `forms/filled__us--10_Schedule-C--p1__typed` −0.1818 on checkboxes, and
  `dense_tables/dense_table_205` −0.1500 on heading formatting.

### The floor was wrong, and a document at 1.0000 is what proved it

The first build of the one-character test was a flat floor: two characters other than whitespace, or
one decimal digit. It is **refused**, and the way it was caught is the reusable part.

Having justified `01030000000007`'s fall by showing the output had moved closer to the ground truth,
the same check had **not** been run on the ParseBench-2 falls, which were reported as ids and
metrics with that one justification standing for all of them. The integration track asked about the
two that fell from a **perfect 1.0000** — the one case where "the metric preferred the wrong shape"
can never be the explanation, because the metric and the document agreed completely beforehand.
Read directly, `ParseBench-2/data/text/text_misc__overlapping.md` heads its sections `# M`, `# O`,
`# P` and `text_multicolumns__3collist.md` heads two with `# U` and `# V`. The baseline wrote all
five. The floor wrote none of them. **A single letter heading an alphabetical index's section is a
section of the document**, so the floor's own comment — "never a section of the document" — was
false, and counting characters was the wrong question.

What ships reads type instead, which is what every other clause of this rule does and what decision
#29's rider requires, since a drop cap could otherwise be told from an index letter by position:

| the line's one character | read as a heading? |
| --- | --- |
| a decimal digit | **always** — a chapter's number, `01030000000021`'s `# 2` |
| a letter, the line under 2× the body em | **yes** — an index's section letter at heading size |
| a letter, the line at 2× the body em or more | no — a drop cap, sunk into the lines it opens |
| anything else, at any size | no — a folio's rule, a bullet, an ampersand, a dingbat |

The `2×` is read off a drop cap's definition rather than fitted: a drop cap spans two or more of the
lines it opens, which is what makes it a drop cap, so its type is at least twice theirs. The mark
exclusion came out of testing rather than reasoning — the size test alone readmitted
`01030000000184`'s bare `↑`, which sits a little over its body em and was that document's level 4.

Measured: opendataloader-bench is **identical** under the floor and the type test, the private
corpus changes one document fewer (11 of 201 rather than 12), the made-up office and financial sets
move nothing either way, and both ParseBench-2 index documents return to **1.0000**. The
calibration is four documents — two drop caps, two indexes — and the integration track found none in
103 further runs over its own corpora, where all 184 single-glyph headings are digits in page-number
columns. **So this is a bound with a reason and a thin corpus, not an optimum**, exactly as the
1.2× heading cut is.

**Both harnesses were run with each lane in its own output directory, and that is not a detail.**
ParseBench v1 names its output after the pipeline and **skips any example whose output is already
there**, so a second lane run in the same checkout scores the first lane's Markdown and reports
`Skipped: 2023, Successful: 0` — it exits 1 with 55 unrelated JPEG refusals listed, which reads like
a provider fault. The first run of this pair was contaminated the same way by an earlier session's
leftovers (`Total: 2068 … Skipped: 10`) and was discarded and redone. **Check `Skipped: 0` before
believing any ParseBench v1 number.** ParseBench-2 takes `--output_dir` and has no such trap.

**What the owner decided, and on what grounds.** Shown the one opendataloader-bench fall with its
before, its after and its ground truth, and the ParseBench pages, the owner landed it on decision
#184's precedent: where being right about a document and scoring well pull apart on these metrics,
the engine follows the document. They then chose to have the type test built rather than land the
floor with the index case recorded as a limitation, which is why the five index headings are not a
limitation in this release. The standing bar is unchanged for everything else.

**One limitation this does not close**, recorded because the measurement above shows its shape: a
drop cap drawn as **more than one character** — a large initial with the next letter set to match —
is still read as a heading, because the test above only asks about a line of one character and the
size clause's minimum em no longer has the body text beside it to hold the line down.
`CAPABILITY.md`'s heading row says so.
