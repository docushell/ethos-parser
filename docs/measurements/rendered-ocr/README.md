# Reading a page from its pixels: accuracy where the text is known

**Measured 2026-12-04** (decision #198) with a release build of `5000c4cb` (`ethos-parser
0.67.0-dev.1`), the recognizer `ethos-parser-ocr` 0.1.0 (`ppocrv5-mobile-v2`) and
`ethos-parser-assist` 0.1.0 (`hayro 0.7.1; pages-400dpi-5mp-v1`), on an Apple M4 Pro.

## Why

A PDF can draw text in a font that states no way back to its characters. The engine leaves those
runs out rather than guess, counts them under `broken-font-encoding` and names each page on stderr.
`--ocr` does not read such a page, because it has drawn text (`docs/07-VERIFY-BOUNDARY.md` §7).
Two shipped commands read it from its pixels instead (decision #198):

```bash
ethos-parser-assist render FILE.pdf PAGE page.png
ethos-parser markdown --source page.png --ocr
```

Since decision #199, `--ocr-undecoded` reads it in one command, and the stderr line names the
flag; the two commands remain for a page the flag cannot read. A broken-font page has no known
text to score that reading against. So this measures the same two commands on pages whose text
**is** known: born-digital pages whose own text layer the record does
not doubt.

## Method

[`run.py`](run.py) takes page 1 of each file in a fixed shuffle and keeps the first N whose record
names no code that doubts the text layer (`broken-font-encoding`, `unmapped-codes-read-from-font`,
hidden, off-page, tiny and background-coloured text, and the rest listed in the script). That text
layer, `markdown --unstyled --source PDF`, is the truth. pdfium's text of the same page checks it;
opendataloader-bench's human ground truth checks both.

| Set | Pages | What |
| --- | --- | --- |
| `ft` | 60 | ParseBench-2 `financial_tables` (47 of the first 107 files were left out: their text layer is doubted, 25 of them for `broken-font-encoding`) |
| `dt` | 40 | ParseBench-2 `dense_tables` |
| `t1` | 40 | ParseBench `table` |
| `odl` | 60 | opendataloader-bench, with its human ground truth |
| `fin` | 10 | every page of the seven made-up financial PDFs ([`../financial-en/`](../financial-en/README.md)) |

[`score.py`](score.py) scores words with the bag-of-words scorer behind `docs/35-OCR-SCOPE.md`
§3's word F1, and numbers **with their signs**: digits alone (L1), with separators (L2), and with a
minus, brackets or `%` (L3). Currency signs are counted per page.

## Results

| Set | Words F1 | Numbers written | Not on the page as written (per 1,000) | Numbers found (recall) |
| --- | --- | --- | --- | --- |
| `fin` | .9873 | 798 | 13.8 | .9912 |
| `ft` | .9813 | 7,056 | 14.7 | .9786 |
| `t1` | .8185 | 6,815 | 58.4; **3.1** without one page turned upside down | .6222 |
| `dt` | .7927 | 18,253 | 26.2 | .7256 |
| `odl` | .9641 | 1,668 | 194.2, mostly text the text layer lacks (below) | .8895 |

**"Not on the page as written" is an upper bound.** A random sample of each set's misses was read
by eye, the recognized line beside the text layer's:

| Set | Sampled | Real misreads | The text layer's side, or the scorer's | Unclear |
| --- | --- | --- | --- | --- |
| `ft` | 25 | 7 | 14 | 4 |
| `dt` | 20 | 11 | 1 | 8 |
| `t1` (without the turned page) | 15 | 6 | 8 | 1 |
| `fin` | 12 | 12 | 0 | 0 |

So about **4 to 7 numbers in 1,000** are misread on financial tables, 1 to 2 on ordinary tables
(leaving out the turned page below), 14 on the made-up invoices, and 14 to 25 on dense tables.
"The text layer's side" is a number the PDF's own text layer spaces or orders differently (`46 9`
for `469`, `10 253` for `10253`, a minus sign set apart from its number), or text it lacks because
it is drawn as paths (chart axes, drawing dimensions), which the recognizer reads correctly.

**What the real misreads are**:

- **The rupee sign is never read.** On the made-up documents all 19 `₹` were lost. Four amounts
  gained a leading 7, so `₹4,93,098.50` became `74,93,098.50`, and one a 7 standing apart
  (`7 5,81,856.23`); others became `†`, `√` or `F`.
  `₹` is in the recognizer's alphabet, so this is the model's reading, not a missing character.
- Zero read as the letter O, or the reverse: `O.8`, `2o17`, `1oo%`, `AC5O0V`, `Sch0ol`.
- A digit added or lost: `20024` for `2024`, `AED 00` for `AED’000`.
- A footnote marker joined to its number: `2018⁴` became `20184`, `$16.8m⁸` became `$16.8m³`.
- On one small-print page, thousands commas read as full stops, 55 times: `2,487,431.98` became
  `2.487.431.98`.
- A minus sign lost in small print: 20 of 1,170 on dense tables; 1 of 775 on financial tables.

**Text missed, not misread.** Eight table pages of small print, holding 1,567 to 4,507 words each,
lost 37 to 69% of them (recall .31 to .63); on five of the eight, what was written was almost all
right (precision .96 to 1.0). The page rule caps a page at 5 megapixels: about 231 dpi for a Letter
page, and 53 to 85 dpi for the three oversized pages here.

**Junk where nothing can be read.** One page of microscopic print gave invented words (`Rand is ie
kadkntk`) instead of nothing. One upright, sparse table page was turned a half by the orientation
model, which then read every line upside down (`E00-EE` for `BC-03E`): 378 of the 431 numbers it
wrote match nothing on the page. It was 1 of 210 pages. A rendered page is always upright, so a
lane that renders the page itself could skip that model.

**Headings.** The recognized Markdown makes a heading of a bare number 172 times, against 89 in
the text layer (63 against 20 on financial tables).

**Against the human ground truth** (opendataloader-bench, 60 pages): the recognized text scores
words F1 .976 and numbers .927; the engine's own text layer scores .975 and .876. The recognizer
reads text the text layer lacks (chart labels, figure text) and joins numbers the text layer
splits.

**The truth checks out.** pdfium's numbers agree with the text layer at .998 precision and .995
recall overall (.959 and .919 on opendataloader-bench, where figures and formulas differ).

**Cost.** Rendering takes 0.03 to 0.11 s a page, a set's mean. Reading takes 4 to 14 s a page
here, three pages at once on four threads each, while other work ran; `docs/35-OCR-SCOPE.md` §3
has the recognizer's cost alone.

**The same bytes twice.** A second run of the script gave identical PNG, text-layer and recognized
Markdown files for all 210 pages.

## The one command (decision #199, stage 3)

**Measured 2026-12-04** with a release build of `183ee7cf` plus the tagged-page fix below,
`ethos-parser-ocr` 0.1.0 (`ppocrv5-mobile-v2`) and `ethos-parser-assist` 0.1.0 (`hayro 0.7.1
without images; pages-400dpi-5mp-v1`), on the same Apple M4 Pro.

`ethos-parser markdown --source PDF --ocr-undecoded` reads a page whose fonts left text undecoded
in one command. It draws the page without its images, reads it with the orientation model
skipped, and places the words on the page at its own scale, where the engine's rules arrange
them. The 210 pages above have good fonts, so the flag would not read them.
[`every-page.patch`](every-page.patch) makes a build read every page that way under
`ETHOS_MEASURE_RENDER_EVERY_PAGE`, and changes nothing else. [`one_command.py`](one_command.py)
reads the 210 pages with it. The truth is the text layer again, from the same commit without the
patch. `score.py` scores both routes against that truth, and [`order.py`](order.py) scores the
words in order: twice their longest common subsequence over the two lengths.

| Set | Words F1, two → one | Not on the page as written, per 1,000 | Numbers found | Words in order |
| --- | --- | --- | --- | --- |
| `fin` | .9873 → .9873 | 13.8 → 13.8 | .9912 → .9912 | .9683 → .9683 |
| `ft` | .9813 → .9813 | 14.7 → 14.7 | .9786 → .9783 | .8425 → .8696 |
| `t1` | .8185 → .8484 | 58.4 → **1.3** | .6222 → .6619 | .7063 → .7902 |
| `dt` | .7927 → .8056 | 26.2 → 18.3 | .7256 → .7389 | .6451 → .6606 |
| `odl` | .9641 → .9813 | 194.2 → 87.0 | .8895 → .8895 | .8763 → .8954 |

- **The page turned upside down is read upright.** A drawn page is upright, so the orientation
  model does not run. `t1`'s misreads fall from 58.4 to 1.3 in 1,000.
- **Fewer numbers made headings.** A bare number written as a heading falls from 172 to 67,
  against 89 in the text layer.
- **The order is kept better on 42 pages and worse on 13** (by .05 or more). The worst two are
  dense tables (`dt-024`, `dt-037`, .93 and .98 → .18 and .27). The recognized words are placed
  at the page's own size, where no table rule accepts them, so the column cut reads the table
  column by column. Read as an image file, where a pixel is a point and the page about three
  times larger, the same words were read as a table. The rules' thresholds are in points; which
  of them to scale for recognized text is not decided here.
- **Text inside a raster image is not read.** The page is drawn without its images. That is what
  makes the drawing the same bytes on every CPU (`assist/README.md`). Against opendataloader-bench's
  human ground truth, numbers fall from .927 to .878, the text layer's own .876. 13 pages lose
  168 numbers the two commands found, and every one of them draws an image.
- **Cost.** 3.2 to 12.2 s a page, a set's mean, for the whole command, three pages at once on
  four threads each. The two commands took 4.2 to 13.6 s here, measured while other work ran.

**Found while measuring, and fixed before these numbers:** on a document that declares its
structure, the recognized words of a page read this way took no layout units, which run only on a
document without structure. Each word was then a paragraph of its own. A page read from its
drawing now takes them (`a_tagged_page_read_from_its_drawing_reads_as_lines`). 4 of the 277
broken-font files carry a structure tree.

## In the drawn text's order (decision #199, after stage 3)

**Measured 2026-12-04** as above, with the same patch over `266d4dbf` plus the change below.

Stage 3's order fell where the recognizer reads a line across two columns, or a page's slabs
differ from its drawn text's. A recognized word now takes the place the order rule gives the drawn
run its box overlaps most. That place is read on the drawn runs alone, with the recognized page's
tables. A word over no drawn run follows the word the recognizer read before it. The order rule
then reads the words in that order. Two simpler orders were measured first:

- **The drawn runs' content-stream order.** A page that draws its table before its title, or its
  footer first, read that way.
- **The drawn page's order without tables.** Tables the recognized page finds were cut into
  columns.

| Set | Words in order: stage 3 | Stream order | Drawn order, no tables | **Drawn order** |
| --- | --- | --- | --- | --- |
| `fin` | .9683 | .9804 | .9804 | **.9804** |
| `ft` | .8696 | .9168 | .9190 | **.9258** |
| `t1` | .7902 | .8092 | .8140 | **.8206** |
| `dt` | .6606 | .6796 | .6589 | **.6764** |
| `odl` | .8954 | .9478 | .9753 | **.9753** |
| `odl`, against the human ground truth | .9005 | .9168 | .9277 | **.9277** |

- **The truth here is the same drawn text** the words are ordered by. The human ground truth is
  the independent check: the text layer itself scores .9339 there, the two commands .9037.
- **Better on 43 pages and worse on 3** than stage 3, by .05 or more. Against the two commands,
  79 better and 13 worse; stage 3 was 42 and 13.
  - The 3 are tables no rule accepts among the recognized words. The drawn page, arranged without
    the table its own detectors would find, is cut into columns: `t1-001`, labels beside values,
    .99 → .87; `t1-026`, one header line, .93 → .87; `dt-008`, a dense table read column by
    column either way, .44 → .27.
  - `dt-024` and `dt-037` still read column by column.
- **Words F1 rises where a hyphenated line end now joins the line after it in its own column**:
  `ft` .9813 → .9825, `odl` .9813 → .9843. Against the human ground truth, numbers go .8775 →
  .8765. That is one token on `odl-034`, where "8x7B-" and "Instruct" now join as the text layer
  joins them.
- **Nothing else moves.** Only a page read from its drawing is reordered, and each truth file is
  byte-identical to stage 3's. The time a page is unchanged.

## Reproduce

```bash
python3 docs/measurements/financial-en/make_financial.py
ETHOS_PARSER_OCR=$PWD/ocr/target/release/ethos-parser-ocr \
PDFIUM_PYTHON=<a python with pypdfium2> \
    python3 docs/measurements/rendered-ocr/run.py target/rendered-ocr
python3 docs/measurements/rendered-ocr/score.py target/rendered-ocr

# Stage 3: a build with every-page.patch applied, copied aside, then the tree restored.
git apply docs/measurements/rendered-ocr/every-page.patch
cargo build --release -p ethos-parser-cli && cp target/release/ethos-parser target/forced
git checkout -- crates/ethos-parser-pdf/src/extract.rs && cargo build --release -p ethos-parser-cli
ETHOS_PARSER_FORCED=$PWD/target/forced ETHOS_PARSER_ASSIST=$PWD/assist/target/release/ethos-parser-assist \
ETHOS_PARSER_OCR=$PWD/ocr/target/release/ethos-parser-ocr \
    python3 docs/measurements/rendered-ocr/one_command.py target/rendered-ocr target/one-command
python3 docs/measurements/rendered-ocr/score.py target/one-command/one
python3 docs/measurements/rendered-ocr/score.py target/one-command/two
python3 docs/measurements/rendered-ocr/order.py target/one-command/two target/one-command/one
```

The audit is by eye. Per-page scores, every unmatched number and every sign difference are in
`score.json`.
