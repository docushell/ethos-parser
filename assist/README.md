# ethos-parser-assist

The assist lane's own process (decisions #143 and #144). It renders a PDF's pages, sends each to a
model server you run, and writes the replies to a file. `ethos-parser extract --assist` runs it and
then reads that file (decision #149, [below](#from-the-engine-extract---assist)).

**Install.** From 0.66.0 every release archive carries this binary beside `ethos-parser`, built
for Linux, Windows and both macOS architectures, and no model: the model runs in a server you
start (below). On Windows `ask` and `check` are refused `curl-not-run`, because the page reaches
`curl` through `/dev/fd` (see the transport); `render` and `identity` work. To build it yourself,
see the last section.

```text
ethos-parser-assist identity                             one JSON line: {"assist","version","renderer","request","renderer_without_images"}
ethos-parser-assist ask SERVER FILE PAGES [MODEL] <PDF   asks for pages PAGES (`1,3,7`); writes the replies to FILE
ethos-parser-assist check SERVER [MODEL]                 is SERVER ready for the lane?
ethos-parser-assist render PDF PAGE OUT.png              page PAGE (from 1) as a PNG; prints "dpi width height"
ethos-parser-assist render --without-images PDF PAGE OUT.png
                                                         the same, with every image left out
```

A PDF of `-` is read from stdin, and an OUT of `-` writes the PNG to stdout and nothing else. That
is how `ethos-parser extract --ocr-undecoded` draws a page whose fonts left text undecoded
(decision #199): `render --without-images - PAGE -`.

`render` exits 1 on a refusal and 2 on bad usage. The refusals are an unreadable file, no such
page and a page with no pixel size. `--without-images` also refuses a page whose Type3 glyphs
draw images, with exit 4: those glyphs are text, often a bitmap font, that the render would leave
out. The engine names that page `type3-glyph-images`, and any other refusal `render-failed`.

## `ask`

- **The request.** Each page is rendered by the page rule below and sent to
  `SERVER/v1/chat/completions` as decision #123 asked it: one PNG data URL, the prompt
  `grounding`, temperature 0, `max_tokens` 12,288, not streamed.
- **The model.** MODEL is `ID[@VERSION]`, and ID is sent as the request's `model`. mlx-vlm loads
  whatever model the request names, so name the served one exactly. Without MODEL, the one model
  `GET /v1/models` lists is used. If it lists none or several, `ask` is refused `model-not-chosen`,
  with the list; mlx-vlm lists the models in the Hugging Face cache too.
- **FILE, the replies file.** Canonical JSON: keys sorted, no whitespace. It holds:
  - `ethos_assist_answers` 1, `source_sha256` (the PDF's bytes), `renderer`, `request`, and
    `model`: `id` as the server reports it, `version`, VERSION or `not-reported`, and `asked`, the
    ID the request named (the engine reads it and does not record it);
  - per page asked, in page order: `page`, `points` (the rendered box in centipoints), `dpi`,
    `width`, `height` and `pixels_sha256`, then `reply` with `finish_reason`, or `error`.
  - Digests are `sha256:<hex>`. `pixels_sha256` is the digest of the PNG sent: the bytes `render`
    writes for that page.
  - The server's address, the key and timings are never written, so the same replies give the
    same bytes.
- **Resume.** FILE is replaced after each page, through a new `FILE.N.part` renamed over it. Run
  `ask` again with the same
  arguments: a page with a reply is kept, and a page with an `error` is asked again. A file for
  another PDF is refused, as are a model the server reports differently and another VERSION
  (`assist-answers-other-source`, `assist-answers-other-model`); a MODEL with no `@VERSION` keeps
  FILE's, since a version left out is not compared. A FILE of errors only holds no reply, and
  takes MODEL, its version too. Once FILE holds a reply, MODEL's
  ID must be its `asked` or its `id`, so a server's alias resumes under either name; any other is
  refused before a page is passed over as answered. A file without `asked` was asked by its `id`.
- **Exit codes.**
  - 0: every page asked has a reply or a named error.
  - 3: done, but some pages could not be rendered (`page-not-rendered` on stderr, one line a
    page); they are not in FILE, and the rest are.
  - 4: the server cannot be reached (`server-unreachable`); FILE keeps the pages done.
  - 5: refused, by name.
  - 1: FILE cannot be written.
  - 2: bad usage.
- **Names.** A page's `error` is `timeout`, `http N`, `reply-unreadable`, `reply-too-large` (over
  64 MiB), `curl-exit-N`, `curl-killed` or `body-not-written`. A reply cut at `max_tokens` is kept
  with `finish_reason: "length"`, and stderr names it `reply-capped`. The refusals are
  `curl-not-found`, `curl-not-run`, `server-not-http`, `key-not-a-header-value`,
  `key-needs-https`, `not-a-pdf`,
  `pages-unreadable`, `page-not-in-document`, `model-not-chosen` and the
  `assist-answers-*` names the engine uses. Progress, one line a page, is on stderr.

## `check`

`check` asks for a committed test page, `data/check-page.pdf`, and prints a line a step. The page
is made-up content: a heading, a sentence and a ruled 3 x 3 table of numbers. For example (times
and token counts vary):
```text
server    answers: GET /v1/models 200 in 12 ms
model     LightOnOCR-3-0.8B   <- every output records this id
version   36d8636925327c671bd8e479c517a004f7566bd9   <- named with the model
page      1 test page, 612 x 792 pt -> 1964 x 2541 px at 231 dpi (hayro 0.7.1)
reply     stop, 412 tokens, 7.9 s; 3 blocks: title, text, table
reads     9 of 9 words, 9 of 9 numbers; table 3 x 3 as drawn
ready     replies parse as lightonocr-3-grounding-v1
```
- **Exit codes.** 0 when ready; 1 when the reply holds no block marker (`reply-format-not-read`:
  a general chat model) or the server answered with an error; 2 when the server cannot be
  reached, `curl` is missing or cannot run, or the key would go unencrypted (`key-needs-https`).
- **A path as the id.** mlx-vlm reports `--model` verbatim, and every output records the id, so
  `check` warns when the id starts with `/` or `~`.

## The transport and the key

Requests go through the system `curl`, run as `curl -q -K -`. The binary links no HTTP crate.
That is the one exception to the engine's no-network rule, scoped to this binary in
[`docs/37-ASSIST-TRANSPORT.md`](../docs/37-ASSIST-TRANSPORT.md).
- **The key.** A cloud API's key is read from `ETHOS_PARSER_ASSIST_KEY` and nowhere else. It reaches
  curl in its config, on its stdin. So it is never in argv, in curl's environment, on disk, in FILE
  or in any output. A local server needs no key. It is sent only to an `https://` server or to
  loopback: with a key set, an `http://` server elsewhere is refused `key-needs-https` before curl
  runs. Without a key, `http://` to another machine is allowed.
- **The page.** It reaches curl on a second pipe, as `/dev/fd/2`, so no file ever holds it, even
  when a run is killed. That makes `ask` and `check` Unix-only for now (macOS, Linux): elsewhere
  they are refused `curl-not-run`.
- **Proxies.** A loopback server — `localhost`, any address of 127.0.0.0/8 written in dotted
  decimal, or `[::1]` — is never reached through a proxy, whatever `http_proxy`, `HTTPS_PROXY` or
  `ALL_PROXY` say. Any other server is reached as your proxy settings and `NO_PROXY` say.
- **Limits.** A reply over 64 MiB is refused `reply-too-large`. curl follows no redirect, and
  SERVER is never read as a curl glob.

## Setup: a model server

### Mac (MLX)

These are the commands of the 2026-11-14 run in which the model read ParseBench's pages drawn by
hayro, run on an M4 Pro, with one change:
- **The change.** That run converted the model to an absolute path (`--mlx-path ~/lighton-mlx`)
  and served that path. mlx-vlm then reports the path as the id, and every output would record it.
- **Here,** the model is converted under `~` and served by a relative name, so the id holds no
  path. mlx-vlm 0.7.12's source returns the request's `model` as the reply's. Run on 2026-11-16
  with a conversion served as `lighton_mlx` from its parent directory: `check` and
  `extract --assist` recorded the id `lighton_mlx`.
- **Two more notes.** `<snapshot dir>` is the directory `hf download` prints. `--host 127.0.0.1`
  matters, since mlx-vlm listens on every interface by default.
```bash
uv venv --python 3.12 ~/lighton && uv pip install --python ~/lighton mlx-vlm==0.7.12 mlx==0.32.4 transformers==5.22.2 pillow==13.0.0 fastapi uvicorn
~/lighton/bin/hf download lightonai/LightOnOCR-3-0.8B --revision 36d8636925327c671bd8e479c517a004f7566bd9
cd ~ && ~/lighton/bin/python -m mlx_vlm convert --hf-path <snapshot dir> --mlx-path LightOnOCR-3-0.8B
cd ~ && HF_HUB_OFFLINE=1 ~/lighton/bin/python -m mlx_vlm.server --host 127.0.0.1 --port 8089 --model LightOnOCR-3-0.8B --max-tokens 12288
ethos-parser-assist check http://127.0.0.1:8089 LightOnOCR-3-0.8B@36d8636925327c671bd8e479c517a004f7566bd9
ethos-parser extract doc.pdf --assist http://127.0.0.1:8089 --assist-model LightOnOCR-3-0.8B@36d8636925327c671bd8e479c517a004f7566bd9 --assist-answers doc.answers.json > doc.json
```

### Linux (vLLM, NVIDIA GPU): not run here

These commands are from ParseBench's LightOnOCR-3 provider. **They have not been run**: this
project has no Linux GPU. vLLM 0.30.0 or later is needed, since earlier versions loop.
```bash
docker run --gpus all -p 127.0.0.1:8089:8000 vllm/vllm-openai:v0.30.0 --model lightonai/LightOnOCR-3-0.8B \
  --revision 36d8636925327c671bd8e479c517a004f7566bd9 --served-model-name lightonai/LightOnOCR-3-0.8B \
  --gpu-memory-utilization 0.85 --limit-mm-per-prompt '{"image": 1}' --max-model-len 24576
ethos-parser-assist check http://127.0.0.1:8089 lightonai/LightOnOCR-3-0.8B@36d8636925327c671bd8e479c517a004f7566bd9
```
A cloud API that serves the model works the same way, with `ETHOS_PARSER_ASSIST_KEY` set.

## From the engine: `extract --assist`

`ethos-parser extract doc.pdf --assist SERVER --assist-answers FILE [--assist-model ID@VERSION]
[--assist-pages trigger|all|LIST]` (decisions #149 and #150):
- **Found** as the recognizer is: `ETHOS_PARSER_ASSIST` (a relative name taken from the working
  directory, never looked up on `PATH`), or `ethos-parser-assist` beside `ethos-parser`; missing, or stating another `renderer` or `request` than the engine reads, it is
  refused by name before any page is asked.
- **Run** as `ethos-parser-assist ask SERVER FILE PAGES [MODEL] <PDF`, its progress passed on to
  stderr, the key in the environment it inherits. Then FILE is read as `--assist-answers FILE`
  reads it, so the output is a function of the PDF and FILE: `extract doc.pdf --assist-answers FILE`
  later gives the same bytes, and a stopped run resumes. A FILE reused from an earlier run keeps
  its pages, and they are attached too; only pages with no reply are asked. A model named without
  `@VERSION` takes FILE's version, as the merge does not compare one left out.
- **Stderr** is passed on line by line from a thread of its own, lossily where it is not UTF-8.
  No timeout is set: each request is bounded by curl's, and a child that hangs otherwise hangs
  `extract`.
- **Pages.** `trigger`, the default, asks for each page the engine's record shows a scan, under 20
  distinct words, a figure, a table, a picture over a quarter of the visible page, or U+FFFD on;
  `all`, every page the record lists; LIST (`1,3,7`, digits only), those pages. A page the record
  does not list, as one `--max-pages` cut, is never asked (`assist-pages-left-out` on stderr). No
  page to ask, and no FILE, gives the engine's record alone, said on stderr
  (`assist-nothing-attached`).
- **Exits, by name.** 3 reads FILE as it stands and says `assist-page-not-rendered`; 4 is
  `assist-server-unreachable`; 5 is this binary's refusal, `assist-` and its name
  (`assist-curl-not-found`, `assist-model-not-chosen`, ...) or the `assist-answers-*` name the
  merge gives; any other exit is refused with this binary's last line. `ethos-parser` exits 2 on
  each, with nothing on stdout.

The tests run both binaries against a fake server on 127.0.0.1 (`tests/transport.rs`, which needs
the engine built: `cargo build -p ethos-parser-cli` at the root, or `ETHOS_PARSER_BIN`), and the
engine's own against `crates/ethos-parser-cli/tests/fake-assist.sh`.

## Why a workspace of its own

- hayro 0.7.1 needs Rust 1.92, and the engine is pinned to 1.88. This workspace uses the
  recognizer's toolchain, 1.98.0 (`rust-toolchain.toml`).
- In `ocr/`, hayro's crates would share `image`, `png` and `zune-jpeg` with the recognizer, so a
  change here could move `--ocr` output. So `assist/` has its own `Cargo.lock` and `deny.toml`, and
  the root and `ocr/` lockfiles do not change.

## The page rule, `pages-400dpi-5mp-v1`

This is decision #123's Ghostscript rule, rendered with hayro:

- dpi = min(400, floor(sqrt(5e6 / inches))), with the inches taken from the page's size in whole
  points.
- Pixel sizes are rounded as Ghostscript rounds them. hayro floors, which leaves 1 px short.
- A page still over 5e6 pixels is shrunk with Lanczos.
- hayro renders the CropBox, intersected with the MediaBox and rotated, on white, written as an
  RGB PNG.

The `renderer` string names this build, hayro's version and the rule. A unit test ties it to
`Cargo.toml` and `Cargo.lock`.

**Measured** (2026-11-15, Apple M4 Pro): page 1 of the 379 ParseBench PDFs sampled by the
2026-11-14 hayro run (*Setup*, above) renders byte for byte the same as that run's renderer did,
with the same `dpi width height` line.

**Pixels on other CPUs** (decision #199, PR #81, 2026-12-04). vello_cpu, and hayro's image
decoders and resampler, pick SIMD paths at run time. CI's `assist-platforms` rendered 105 fixture
pages on Linux x86-64 and arm64, Windows x86-64 and macOS on both:

- **With images**, three pages that draw them rendered other bytes on x86-64 than on arm64, and
  one of those differed again on Windows. Vello at its scalar level did not change that. So
  `render` and the pages `ask` sends are not the same bytes on every machine.
- **Without images** (`--without-images`), every page rendered the same bytes on all five. That
  render needs hayro patched, so hayro is vendored: `vendor/hayro-0.7.1/ETHOS-PATCH.md`. With
  images drawn, the patched hayro renders those pages as the published one does.

`tests/data/renders.txt` pins the 105 pages rendered without images, and `assist-platforms` checks
them on every pull request and every push to main. Its x86-64 runners all have AVX2, so the
SSE4.2 and scalar paths are not run; the recognizer refuses such a CPU anyway. The digest is the
PNG's, so a change in encoding alone would show as a page that moved. To write the file again
after a deliberate change, run the test with `ETHOS_ASSIST_BLESS=1`, and say in the commit why
the bytes moved.

## Build and check

```bash
cd assist
cargo build --release --locked
cargo fmt --check
cargo clippy --release --all-targets --locked -- -D warnings
cargo test --release --locked
```

The tests need `curl` on `PATH` and nothing beyond loopback: `tests/transport.rs` runs `ask`,
`check` and the engine's `extract --assist` against a fake server on 127.0.0.1, with an empty
environment. The engine comes from `ETHOS_PARSER_BIN`, or the root's `target/debug/ethos-parser`,
which the gate and CI build first.

`ci/assist.sh` runs the last four lines in `ci/gate.sh` and in CI. Both also run
`cargo deny --manifest-path assist/Cargo.toml check` from the repository root. cargo-deny then reads `assist/deny.toml`, which allows Apache-2.0, MIT, BSD-3-Clause, Zlib and
Unicode-3.0, has no GPL or AGPL, and copies the root's network bans.

hayro embeds data that is not a crate: the Foxit standard-14 fonts from PDFium (BSD-3-Clause),
Adobe's CMaps (BSD-3-Clause), a CGATS ICC profile (CC0) and LAB.icc (LCMS2). Their notices are in
`NOTICE`, which every release archive carries, with every crate `Cargo.lock` locks and its licence;
a unit test holds that list to the lockfile, so a dependency change updates `NOTICE` too.
