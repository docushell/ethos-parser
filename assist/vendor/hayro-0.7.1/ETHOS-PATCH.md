# hayro 0.7.1, patched

Upstream: <https://github.com/LaurenzV/hayro>, crate `hayro` 0.7.1 (commit
`1e5b8eb7bfe03afe431ed0bc1d704c9432323ef6`, `.cargo_vcs_info.json`), licensed Apache-2.0 OR MIT
(used here under Apache-2.0). Vendored so `ethos-parser-assist render --without-images` gives the
same bytes on every CPU (decision #199, `assist/README.md`).

**Why.** hayro's image path picks SIMD code by CPU at run time: pic-scale resamples, zune-jpeg
decodes JPEG and moxcms converts colour. On CI, three of 105 fixture pages, each drawing images,
rendered other bytes on x86-64 than on arm64, and one of them differed again between Windows and
the other x86-64 runners. Pinning vello to its scalar level did not change that. Every page that
draws no image rendered the same bytes on all five platforms. With images left out, all 105 did
(PR #81, 2026-12-04).

**The change.** `src/lib.rs` adds `render_without_images`, which renders as `render` does with
every image left out. `draw_image` returns before an image is decoded or resampled, so none of
those three crates runs. It also returns a count of the images Type3 glyphs drew that were left
out. Such a glyph is text, often a bitmap font, so a nonzero count means text that shows on the
page is missing from the pixmap. `ethos-parser-assist` refuses such a page.

- `src/renderer.rs` gives `Renderer` a field, `images`. A pattern's, a soft mask's and an image's
  own renderers inherit it.
- `fill_glyph` and `stroke_glyph` mark a Type3 glyph's drawing in it.
- `draw_soft_mask` takes it as a parameter.
- `push_transparency_group` and `set_soft_mask` draw a soft mask through one method,
  `soft_mask`. In a render without images, its cache holds a Type3 glyph's mask apart from the
  page's. So the images that mask leaves out are counted, once per mask, even where the page drew
  the same mask first (PR 83's review). Upstream's two copies of that lookup, marked
  `TODO: Deduplicate`, go with it.
- `render` passes `draw: true` and is unchanged otherwise. On the 105 fixture pages its digests
  equal those blessed from the crates.io build (`tests/data/renders.txt` at `79a106d7`).

Each new piece is marked "Ethos fork". The rest of the diff passes `images` along: a parameter,
the import of `Cell`, and the field's copies. Beyond `src/lib.rs`, `src/renderer.rs` and this file,
the copy is the published crate as cargo unpacks it, without `.cargo-ok`, the marker cargo writes.
To check:

```bash
curl -sL https://static.crates.io/crates/hayro/hayro-0.7.1.crate -o /tmp/hayro.crate
shasum -a 256 /tmp/hayro.crate   # c4caa128ab87fd48ffb7490617cf93f77f606820dffbc9fd9ef6ab0ed077f56d
tar xzf /tmp/hayro.crate -C /tmp && diff -r /tmp/hayro-0.7.1 assist/vendor/hayro-0.7.1
```

That digest is the one `assist/Cargo.lock` held for hayro before the fork; a path dependency has
none there.

**Upstream.** A `render_images` switch beside `InterpreterSettings::render_annotations`, with a
way to learn what a Type3 glyph lost, would let this fork go. Until then, a hayro upgrade
re-applies this patch and re-blesses `tests/data/renders.txt`.
