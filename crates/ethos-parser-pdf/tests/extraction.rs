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

//! M3 acceptance (`docs/history/05-MILESTONES.md`).
//!
//! Fixtures resolve through `fixtures/manifest.json`'s three roots exactly as the oracle harness
//! resolves them. **A missing corpus is a failure, never a skip.**

use std::path::PathBuf;

use ethos_parser_core::{DerivationClass, GeometryAbsence, GeometryPresence, Profile};
use ethos_parser_pdf::{Document, ExtractArtifact, TextRun};

// -------------------------------------------------------------------------------------------
// Fixture resolution
// -------------------------------------------------------------------------------------------

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("manifest dir has two ancestors")
        .to_path_buf()
}

fn manifest() -> serde_json::Value {
    let p = repo_root().join("fixtures/manifest.json");
    serde_json::from_slice(
        &std::fs::read(&p)
            .unwrap_or_else(|e| panic!("manifest unreadable at {}: {e}", p.display())),
    )
    .expect("manifest is valid JSON")
}

fn path_in(root_name: &str, rel: &str) -> PathBuf {
    let m = manifest();
    let decl = &m["roots"][root_name];
    assert!(!decl.is_null(), "manifest declares no root `{root_name}`");
    let root = match decl["env"].as_str().and_then(|e| std::env::var(e).ok()) {
        Some(v) => PathBuf::from(v),
        None => repo_root().join(decl["default"].as_str().expect("default")),
    };
    let p = root.join(rel);
    assert!(
        p.is_file(),
        "fixture `{rel}` missing from `{root_name}` at {}. A missing corpus is a failure, never \
         a skip.",
        p.display()
    );
    p
}

fn conformance(rel: &str) -> PathBuf {
    path_in("conformance", rel)
}
fn engine_fx(name: &str) -> PathBuf {
    path_in("engine", &format!("{name}/document.pdf"))
}

fn extract_ok(path: PathBuf) -> ExtractArtifact {
    let profile = Profile::default();
    let doc = Document::open(&path, &profile).expect("document opens");
    ethos_parser_pdf::extract(&doc, &profile).expect("document extracts")
}

fn runs(a: &ExtractArtifact) -> Vec<&TextRun> {
    a.runs().collect()
}

// -------------------------------------------------------------------------------------------
// 1. All four show-text operators
// -------------------------------------------------------------------------------------------

/// `'` and `"` produce text, and their text is not lost.
///
/// The `"` operator is absent from pdf-inspector's operator match: its text vanishes, adjacent
/// runs merge with corrupt geometry, and the output stays well-formed — undetectable downstream
/// (parity checklist P6). This is the fixture that would have caught it.
#[test]
fn the_quote_show_text_operators_do_not_lose_text() {
    let a = extract_ok(engine_fx("show-text-quote-operators"));
    let texts: Vec<&str> = runs(&a).iter().map(|r| r.text.as_str()).collect();

    assert_eq!(
        texts,
        vec!["plain Tj", "apostrophe op", "quote op"],
        "all three show-text operators must produce their text"
    );

    // Each landed on its own line, so the runs did not merge.
    let ys: Vec<i64> = runs(&a).iter().map(|r| r.locator.origin_y).collect();
    let mut sorted = ys.clone();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(
        sorted.len(),
        3,
        "each operator moved to its own line: {ys:?}"
    );
}

// -------------------------------------------------------------------------------------------
// 2. Unknown operator fails closed
// -------------------------------------------------------------------------------------------

/// An unrecognised operator stops the parse, **through the public API**.
///
/// Rewritten at M7 as part of the API freeze. The earlier version reached into
/// `ethos_parser_pdf::ops` and `ethos_parser_pdf::content` to drive the interpreter directly, which made two
/// internal modules part of the published surface for the sake of one assertion. The interpreter
/// is now tested where it lives (`content.rs`), and this asserts the property a caller actually
/// depends on: a real document, one operator token overwritten in place, refused with a named
/// error and no artifact.
///
/// The substitution is same-length, so `/Length` stays honest and the document remains
/// structurally valid — the refusal is about the operator and nothing else.
#[test]
fn an_unknown_operator_produces_no_artifact() {
    let original = std::fs::read(engine_fx("measured-ink-box")).expect("fixture readable");
    let at = original
        .windows(4)
        .position(|w| w == b" Tj ")
        .expect("the fixture shows text with a Tj operator");
    let mut mutant = original.clone();
    mutant[at + 1..at + 3].copy_from_slice(b"Zq");

    let profile = Profile::default();

    // The control: unmodified, this fixture extracts.
    assert!(
        Document::open_bytes(&original, &profile)
            .and_then(|d| ethos_parser_pdf::extract(&d, &profile))
            .is_ok(),
        "the control must extract, or the mutant proves nothing"
    );

    let doc = Document::open_bytes(&mutant, &profile)
        .expect("the document is still structurally valid — only the operator changed");
    let e = ethos_parser_pdf::extract(&doc, &profile)
        .expect_err("an unknown operator must stop the parse");

    assert_eq!(e.code(), "unsupported", "got {e}");
    assert!(
        e.to_string().contains("Zq"),
        "the offending token must be named: {e}"
    );
}

// -------------------------------------------------------------------------------------------
// 3. Tz applies to the advance
// -------------------------------------------------------------------------------------------

/// The same string at `Tz 100` and `Tz 50` advances in exactly a 2:1 ratio.
///
/// pdf-inspector implements no `Tz` anywhere in its tree, so its advance widths are wrong on any
/// document that uses it.
#[test]
fn horizontal_scaling_changes_the_advance() {
    let a = extract_ok(engine_fx("horizontal-scaling-tz"));
    let rs = runs(&a);
    assert_eq!(rs.len(), 2, "one run per Tz setting");
    assert_eq!(rs[0].text, "AAAA");
    assert_eq!(rs[1].text, "AAAA", "identical text, so only Tz differs");

    let full = rs[0].locator.advance.expect("widths are in the document");
    let half = rs[1].locator.advance.expect("widths are in the document");
    assert_eq!(
        full,
        half * 2,
        "Tz 50 must halve the advance: got {full} and {half}"
    );
}

// -------------------------------------------------------------------------------------------
// 4. No box derived from a font size
// -------------------------------------------------------------------------------------------

/// A font with no metrics yields typed absence, never a font-size-shaped box.
#[test]
fn a_font_without_metrics_yields_typed_absence() {
    // Was `synthetic/simple-text` — standard-14 Helvetica with no /FontDescriptor — until
    // decision #22 vendored the Core-14 AFMs and made that document's metrics readable. It is now
    // the fixture nothing can answer for: /ArialMT, no /Widths, no descriptor.
    let a = extract_ok(engine_fx("absent-font-widths"));
    let r = runs(&a)[0];

    assert_eq!(
        r.geometry,
        GeometryPresence::Absent(GeometryAbsence::NotReportedByReader),
        "no metrics means no box"
    );
    assert!(
        r.font_size > 0,
        "the font size is still recorded — it is a real property"
    );
    assert!(
        r.geometry.measured().is_none(),
        "and it is not reachable as a box"
    );
}

/// The measured path produces a box computed from declared ascent and descent, not from the size.
#[test]
fn measured_metrics_produce_a_box_that_is_not_the_font_size() {
    let a = extract_ok(engine_fx("measured-ink-box"));
    let r = runs(&a)[0];
    let rect = r
        .geometry
        .measured()
        .expect("this fixture carries a FontDescriptor");

    // Ascent 718, descent -207, size 24pt, baseline at 72pt from the top.
    // top    = 72 - 718/1000*24 = 54.768pt -> 5477 centipoints
    // bottom = 72 + 207/1000*24 = 76.968pt -> 7697 centipoints
    assert_eq!(rect.y0(), 5477, "top edge is baseline minus scaled ascent");
    assert_eq!(
        rect.y1(),
        7697,
        "bottom edge is baseline plus scaled descent"
    );

    let height = rect.y1() - rect.y0();
    assert_ne!(
        height, r.font_size,
        "the box height must not equal the font size — that conflation is pdf-inspector's P5 defect"
    );
    assert_eq!(height, 2220, "718 + 207 = 925 thousandths of 24pt");
}

/// A real document that carries its type size in the text matrix gets real boxes.
///
/// **The regression this exists for.** `ink_box` used to scale ascent and descent by the raw
/// `Tf` operand. `measured_metrics_produce_a_box_that_is_not_the_font_size` above covers only the
/// case where the operand *is* the size, so it passed throughout — and on
/// `nist-sp-800-207`, which sets `Tf /F 1` and carries the size in the text matrix (the population
/// `docs/19-BLOCK-SUBDIVISION-SCOPE.md` §2 describes), **all 82 909 measured boxes came out between
/// 110 and 123 centipoints** — every one of them a hairline about 1.1pt tall, on a document whose
/// body text is 13pt.
///
/// Nothing caught it: the geometry section is not covered by `representation_c14n_sha256`, so the
/// artifact hash was byte-identical before and after the fix.
///
/// The assertion is deliberately loose. It is not pinning a layout; it is asserting that a box on a
/// text-bearing page is a plausible *glyph* height and not a rounding artefact.
#[test]
fn a_matrix_carried_type_size_produces_a_real_box() {
    let path = repo_root().join("fixtures/gate/nist-sp-800-207.pdf");
    if !path.exists() {
        // The gate fixtures are large and not every checkout carries them. Absent is not a pass:
        // say so loudly rather than reporting green on a test that did not run.
        eprintln!("SKIP: {} absent", path.display());
        return;
    }
    let a = extract_ok(path);

    // The height ACROSS each run's own baseline. Since docs/22 §9 items 1 and 2 this document's
    // vertical margin note has boxes too — 2 800 runs, 280 of them a glyph or two long — and for
    // a run drawn up the page `y1 - y0` is its length, not its envelope. A vertical box is the one
    // whose origin sits on a horizontal edge between its x edges.
    let mut heights: Vec<i64> = runs(&a)
        .iter()
        .filter_map(|r| r.geometry.measured().map(|rect| (r, rect)))
        .map(|(r, rect)| {
            let (ox, oy) = (r.locator.origin_x, r.locator.origin_y);
            let vertical = rect.x0() < ox && ox < rect.x1() && (oy == rect.y0() || oy == rect.y1());
            if vertical {
                rect.x1() - rect.x0()
            } else {
                rect.y1() - rect.y0()
            }
        })
        .collect();
    assert!(
        heights.len() > 1_000,
        "expected thousands of measured boxes on this document, got {}",
        heights.len()
    );

    heights.sort_unstable();
    let median = heights[heights.len() / 2];

    // 200 centipoints is 2pt. No glyph on a readable page is 2pt tall, so anything at or below
    // this is the scaling defect and not a small font.
    let hairlines = heights.iter().filter(|&&h| h <= 200).count();
    assert_eq!(
        hairlines,
        0,
        "{hairlines} of {} boxes are 2pt or shorter — ink_box is scaling by the Tf operand again, \
         not by the rendered em (median height {median}cp)",
        heights.len()
    );
    assert!(
        median > 400,
        "median box height {median}cp is under 4pt; the vertical scale is wrong"
    );
}

/// One page drawing `(abcde)` at (50, 50), 10 pt, in a Type 3 font whose five codes all name one
/// CharProc, with the given `/FontMatrix`, `/Widths` entry, descriptor ascent/descent and glyph.
fn type3_page(
    font_matrix: &str,
    widths: &str,
    ascent: i64,
    descent: i64,
    charproc: &str,
) -> Vec<u8> {
    type3_page_drawing(
        "BT /F1 10 Tf 50 50 Td (abcde) Tj ET",
        font_matrix,
        widths,
        ascent,
        descent,
        charproc,
    )
}

/// [`type3_page`] drawing `content` instead, where `/F2` names Helvetica.
fn type3_page_drawing(
    content: &str,
    font_matrix: &str,
    widths: &str,
    ascent: i64,
    descent: i64,
    charproc: &str,
) -> Vec<u8> {
    let stream = |data: &str| format!("<< /Length {} >>\nstream\n{data}\nendstream", data.len());
    let objects: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] \
           /Resources << /Font << /F1 5 0 R /F2 << /Type /Font /Subtype /Type1 \
           /BaseFont /Helvetica >> >> >> /Contents 4 0 R >>"
            .to_vec(),
        stream(content).into_bytes(),
        format!(
            "<< /Type /Font /Subtype /Type3 /FontBBox [0 {descent} {widths} {ascent}] \
             /FontMatrix [{font_matrix}] /CharProcs << /a 7 0 R >> /Encoding << /Type /Encoding \
             /Differences [97 /a /a /a /a /a] >> /FirstChar 97 /LastChar 101 \
             /Widths [{widths} {widths} {widths} {widths} {widths}] /FontDescriptor 6 0 R \
             /Resources << >> >>"
        )
        .into_bytes(),
        format!(
            "<< /Type /FontDescriptor /FontName /T3 /Flags 4 /FontBBox [0 {descent} {widths} \
             {ascent}] /ItalicAngle 0 /Ascent {ascent} /Descent {descent} /CapHeight {ascent} \
             /StemV 10 >>"
        )
        .into_bytes(),
        stream(charproc).into_bytes(),
    ];
    pdf_from_objects(&objects)
}

/// **A Type 3 box is kept only where its `/FontMatrix` leaves the vertical at the default**
/// (docs/22 §9 item 6).
///
/// The same five glyphs, 7 pt tall at 10 pt, drawn twice: once in a 1000-unit glyph space, once in
/// p20's 100-unit one. At the default both readings of the descriptor agree and the box is the
/// ink. Under `0.01` the specification's reading and LibreOffice 7.5-7.6's disagree by a factor of
/// ten, and nothing in the file says which one it is — so there is no box, and the advance, which
/// the matrix does state, is unchanged.
#[test]
fn a_type3_box_is_kept_only_at_the_default_font_matrix() {
    let profile = Profile::default();
    let run = |pdf: Vec<u8>| {
        let d = Document::open_bytes(&pdf, &profile).expect("opens");
        let a = ethos_parser_pdf::extract(&d, &profile).expect("extracts");
        let rs = runs(&a);
        assert_eq!(rs.len(), 1, "one run");
        assert_eq!(rs[0].text, "aaaaa");
        assert_eq!(
            rs[0].locator.advance,
            Some(2500),
            "5 glyphs of half an em at 10 pt"
        );
        rs[0].geometry
    };

    let default = run(type3_page(
        "0.001 0 0 0.001 0 0",
        "500",
        700,
        -200,
        "500 0 0 -200 500 700 d1 0 0 500 700 re f",
    ));
    let rect = default
        .measured()
        .unwrap_or_else(|| panic!("the default matrix keeps its box, got {default:?}"));
    assert_eq!(
        [rect.x0(), rect.y0(), rect.x1(), rect.y1()],
        [5000, 34300, 7500, 35200],
        "baseline y 350 in the top-left system, 7 pt above and 2 pt below"
    );

    assert_eq!(
        run(type3_page(
            "0.01 0 0 0.01 0 0",
            "50",
            70,
            -20,
            "50 0 0 -20 50 70 d1 0 0 50 70 re f",
        )),
        GeometryPresence::Absent(GeometryAbsence::NotReportedByReader),
        "under 0.01 the envelope's units are unstated, so neither 0.9 pt nor 9 pt is a measurement"
    );
}

/// Structural: no code path assigns a box dimension from the font size.
#[test]
fn no_source_line_derives_a_box_from_the_font_size() {
    let src_dir = repo_root().join("crates/ethos-parser-pdf/src");
    let mut offenders = Vec::new();
    let mut files = 0usize;
    let mut lines = 0usize;
    for entry in std::fs::read_dir(&src_dir).expect("src readable") {
        let path = entry.expect("entry").path();
        if path.extension().is_some_and(|e| e == "rs") {
            files += 1;
            let src = std::fs::read_to_string(&path).expect("readable");
            for (n, line) in src.lines().enumerate() {
                lines += 1;
                if line.trim_start().starts_with("//") {
                    continue;
                }
                let squashed: String = line.chars().filter(|c| !c.is_whitespace()).collect();
                for bad in ["height=font_size", "height:font_size", "height=fontsize"] {
                    if squashed.contains(bad) {
                        offenders.push(format!("{}:{}", path.display(), n + 1));
                    }
                }
            }
        }
    }
    // **A guard that reads nothing passes.** This asserted an empty offender list and nothing
    // else, so a renamed directory, a `src/` reorganised into subdirectories `read_dir` does not
    // descend into, or a walk that simply stopped working would all have come out green while
    // reading no source at all. The floors are what make the empty list mean something; both sit
    // just below the real numbers at v2-S13.1, twenty-eight files and 16,201 lines.
    assert!(
        files >= 25,
        "only {files} source file(s) scanned in {}; the walk is broken, not the source",
        src_dir.display()
    );
    assert!(
        lines >= 14_000,
        "only {lines} source line(s) scanned; the walk is broken, not the source"
    );
    assert!(
        offenders.is_empty(),
        "a box dimension is derived from the font size: {offenders:?}"
    );
}

// -------------------------------------------------------------------------------------------
// 5. Synthesized characters
// -------------------------------------------------------------------------------------------

/// A `TJ` gap wide enough to be a word break inserts a space, flagged at the character.
#[test]
fn a_synthesized_space_is_flagged_where_it_is_created() {
    let a = extract_ok(engine_fx("synthesized-space-tj"));
    let rs = runs(&a);

    let first = rs
        .iter()
        .find(|r| r.text.starts_with("one"))
        .expect("the first run");
    assert_eq!(first.text, "one ", "the gap became a space");
    assert_eq!(first.synthesized.len(), 1, "exactly one inserted character");
    assert_eq!(
        first.synthesized[0].char_index, 3,
        "flagged at the index it occupies in the run's text"
    );
    assert_eq!(
        first.synthesized[0].reason,
        ethos_parser_pdf::SynthesisReason::TjGap
    );

    // The document's own characters are not flagged.
    let second = rs.iter().find(|r| r.text == "two").expect("the second run");
    assert!(second.synthesized.is_empty());
}

#[test]
fn synthesized_flags_survive_canonicalization() {
    let a = extract_ok(engine_fx("synthesized-space-tj"));
    let bytes = a.to_canonical_bytes().expect("canonical");
    let s = String::from_utf8(bytes.clone()).expect("utf8");
    assert!(
        s.contains("\"reason\":\"tj-gap\""),
        "the flag reaches the wire"
    );

    let back: ExtractArtifact = serde_json::from_slice(&bytes).expect("round trips");
    assert_eq!(back, a);
}

/// **The extract reader refuses a shape it does not read** (review 2026-09-26) — and still
/// reads `0.4.0`, the shape before the outline slice, which `outlines` defaults for.
#[test]
fn the_extract_reader_refuses_a_shape_it_does_not_read() {
    let good = serde_json::to_value(extract_ok(engine_fx("synthesized-space-tj"))).unwrap();
    assert!(serde_json::from_value::<ExtractArtifact>(good.clone()).is_ok());
    for (key, value) in [
        ("schema_version", "9.9.9"),
        ("schema_version", "0.0.0"),
        ("schema_version", "0.3.0"),
        ("artifact_type", "not.an.artifact.v7"),
    ] {
        let mut bad = good.clone();
        bad["identity"][key] = value.into();
        let err = serde_json::from_value::<ExtractArtifact>(bad).err();
        assert!(
            err.is_some_and(|e| e.to_string().contains("Refusing rather than")),
            "{key} `{value}` must be refused"
        );
    }

    let mut before_outlines = good.clone();
    before_outlines["identity"]["schema_version"] = "0.4.0".into();
    before_outlines.as_object_mut().unwrap().remove("outlines");
    let read: ExtractArtifact = serde_json::from_value(before_outlines).expect("0.4.0 reads");
    assert!(read.outlines.is_empty());
}

#[test]
fn text_taken_verbatim_carries_no_synthesis_flags() {
    let a = extract_ok(conformance("synthetic/simple-text/document.pdf"));
    for r in runs(&a) {
        assert!(
            r.synthesized.is_empty(),
            "`{}` was read from the document and must not be flagged as authored",
            r.text
        );
    }
}

// -------------------------------------------------------------------------------------------
// 6. Ligature caveat
// -------------------------------------------------------------------------------------------

/// One code, several scalars — declared, not reconciled.
#[test]
fn the_ligature_fixture_declares_its_scalar_code_mismatch() {
    let a = extract_ok(conformance(
        "synthetic/ligature-fi-embedded-font/document.pdf",
    ));
    let r = runs(&a)[0];

    assert_eq!(r.text, "office file");
    assert_eq!(
        r.char_codes,
        vec![1, 2, 3, 4, 5, 6, 3, 7, 5],
        "nine codes, as the content stream writes them"
    );
    // Type 3 /Widths [600 350 500 500 500 250 300] from code 1: codes 1 2 3 4 5 6 3 7 5 sum to
    // 4000 thousandths of 24pt, 96pt. The `fi` code advances once each time it appears; an advance
    // per character would add two more 500s and reach 12000.
    assert_eq!(
        r.locator.advance,
        Some(9600),
        "one advance per code, however many characters it decodes to"
    );
    assert_eq!(r.text.chars().count(), 11, "eleven characters");
    assert!(
        r.scalar_code_mismatch,
        "11 scalars from 9 codes must be declared on the wire"
    );
    assert_eq!(
        r.scalar_code_mismatch,
        r.compute_scalar_code_mismatch(),
        "the stored flag must equal the recomputed one"
    );
}

#[test]
fn a_run_without_ligatures_declares_no_mismatch() {
    let a = extract_ok(conformance("synthetic/simple-text/document.pdf"));
    let r = runs(&a)[0];
    assert!(!r.scalar_code_mismatch);
    assert_eq!(r.text.chars().count(), r.char_codes.len());
}

// -------------------------------------------------------------------------------------------
// 7. Hyphenation policy — explicit non-rejoin
// -------------------------------------------------------------------------------------------

/// v0 does **not** rejoin hyphenated line breaks, and the golden records that.
///
/// The alternative would be a `Computed`, reversible rejoin. It is not implemented because
/// distinguishing a soft break-hyphen from a real compound hyphen ("well-known" split across
/// lines) needs a dictionary, and a rule that guesses is the cliff-shaped heuristic this project
/// refuses everywhere else. Silent rejoining is forbidden outright; **not** rejoining is a stated
/// policy with this test as its record.
#[test]
fn hyphenated_line_breaks_are_not_rejoined_and_that_is_the_policy() {
    let a = extract_ok(conformance("synthetic/hyphenated-line-break/document.pdf"));
    let rs = runs(&a);

    assert_eq!(rs.len(), 2, "two runs, one per line");
    assert_eq!(
        rs[0].text, "hyphen-",
        "the trailing hyphen is preserved verbatim"
    );
    assert_eq!(rs[1].text, "ated");

    for r in &rs {
        assert_eq!(
            r.derivation,
            DerivationClass::Extracted,
            "no Computed rejoin node exists, so nothing claims to be derived"
        );
        assert!(r.synthesized.is_empty(), "and nothing was inserted");
    }

    // The source bytes are trivially recoverable: they are the run texts, unmodified.
    let joined: String = rs.iter().map(|r| r.text.as_str()).collect();
    assert_eq!(joined, "hyphen-ated");
}

// -------------------------------------------------------------------------------------------
// 8. Rotation
// -------------------------------------------------------------------------------------------

#[test]
fn a_rotated_page_reports_its_rotation_and_transformed_geometry() {
    let a = extract_ok(conformance("synthetic/rotation-90/document.pdf"));
    let page = &a.pages[0];

    assert_eq!(page.rotation, 90, "the page declares its rotation");
    // MediaBox is 144x300; a quarter turn swaps the visible dimensions.
    assert_eq!(page.width, 30000, "display width is the media height");
    assert_eq!(page.height, 14400, "display height is the media width");

    let r = &page.runs[0];
    assert_eq!(r.text, "Rotate Ninety");
    // Content places the text at user (36, 72). Under /Rotate 90 the bottom-left corner becomes
    // the top-left, so (x, y) -> (y, x).
    assert_eq!(
        (r.locator.origin_x, r.locator.origin_y),
        (7200, 3600),
        "geometry is in the declared system after rotation, not raw user space"
    );

    // And it lands inside the page.
    assert!(r.locator.origin_x <= page.width);
    assert!(r.locator.origin_y <= page.height);

    // docs/22 §9 item 2. The box turns with the page, and turned it runs past the page's edge.
    // The pen runs up user x from 36 to 145.044, which /Rotate 90 lays along display y from 36
    // to 145.044 — past a display height of 144. Ethos's own `layout.json` for this fixture has
    // [6824, 3742, 8489, 14488], past 14400 too. So the box is measured and un-emittable, exactly
    // as D4-S5 answers ink the document draws off its page. Through 0.57.0 it was a horizontal
    // box that fit, which was the wrong rectangle.
    //
    // Decision #204: it runs PAST the edge, it does not clear the page -- 36 to 145.044 against a
    // display height of 144 is one point of overshoot and the rest on the page -- so the absence
    // is `MeasuredAcrossPageEdge`, and a projection that leaves out unreadable text keeps it.
    assert_eq!(
        r.geometry,
        GeometryPresence::Absent(GeometryAbsence::MeasuredAcrossPageEdge),
        "the turned box runs past the page, and is not laid along x to fit"
    );
    assert!(
        !r.findings
            .contains(&ethos_parser_core::TextFinding::OffPage),
        "the origin (7200, 3600) is on the page, and the finding tests the origin"
    );
    let repr = ethos_parser_pdf::to_representation(&a, &Profile::default())
        .expect("a turned box past the page still seals");
    let declared = repr
        .payload()
        .assurance
        .limitations
        .iter()
        .find(|l| l.code == ethos_parser_core::codes::GEOMETRY_ABSENT_NOT_GROUNDABLE)
        .expect("the run is not groundable, so the gap is declared");
    for expected in [
        "1 of 1 text node(s)",
        "**Four reasons",
        "(v1-S6.2, D4-S5, v2.2-S3)",
        "have their origin inside the visible page",
    ] {
        assert!(
            declared.detail.contains(expected),
            "missing `{expected}`: {}",
            declared.detail
        );
    }
    assert!(
        !declared
            .detail
            .contains("its origin and an `off-page-text` finding"),
        "the sentence must not claim a finding this run does not carry: {}",
        declared.detail
    );
}

/// **`/Rotate` turns the side a box lies on, not only the line it lies along.**
///
/// `rotation-90`, the only `/Rotate` text in any corpus, runs past its page, so it pins no box.
/// These two pages show the same upright run, `(AB)` at user (50, 60), 10 pt, 5 pt per glyph,
/// Helvetica's 718/−207. A quarter turn lays the pen down the page with the glyph tops toward +x;
/// a half turn lays it toward −x with the tops toward +y. Carrying the pen through `/Rotate` but
/// not the glyphs' y axis would keep both lines and put both boxes on the far side of them.
#[test]
fn a_rotated_page_puts_the_box_on_the_side_the_glyph_tops_point() {
    let widths: String = std::iter::repeat_n("500", 95).collect::<Vec<_>>().join(" ");
    let stream = b"BT /F1 10 Tf 1 0 0 1 50 60 Tm (AB) Tj ET";
    let page = |rotate: u32| {
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 300] /Rotate {rotate} \
             /Resources << /Font << /F1 6 0 R >> >> /Contents 5 0 R >>"
        )
        .into_bytes()
    };
    let objects: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".to_vec(),
        page(90),
        page(180),
        format!("<< /Length {} >>\nstream\n", stream.len())
            .into_bytes()
            .into_iter()
            .chain(stream.iter().copied())
            .chain(b"\nendstream".iter().copied())
            .collect(),
        format!(
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding \
             /FirstChar 32 /LastChar 126 /Widths [{widths}] >>"
        )
        .into_bytes(),
    ];

    let profile = Profile::default();
    let d = Document::open_bytes(&pdf_from_objects(&objects), &profile).expect("opens");
    let a = ethos_parser_pdf::extract(&d, &profile).expect("extracts");
    let rect = |i: usize| {
        let r = &a.pages[i].runs[0];
        assert_eq!(r.text, "AB");
        let b = r
            .geometry
            .measured()
            .unwrap_or_else(|| panic!("page {i} should be measured, got {:?}", r.geometry));
        [b.x0(), b.y0(), b.x1(), b.y1()]
    };

    assert_eq!(a.pages[0].rotation, 90);
    assert_eq!(
        rect(0),
        [5793, 5000, 6718, 6000],
        "down the page from (60, 50), tops toward +x: x 60 − 2.07 to 60 + 7.18"
    );
    assert_eq!(a.pages[1].rotation, 180);
    assert_eq!(
        rect(1),
        [14000, 5793, 15000, 6718],
        "toward −x from (150, 60), tops toward +y: y 60 − 2.07 to 60 + 7.18"
    );
}

/// One page of Helvetica runs, 5 pt a glyph at 10 pt, turned by `/Rotate` `rotate`, drawing `stream`.
fn helvetica_page(rotate: u32, stream: &[u8]) -> ExtractArtifact {
    helvetica_page_with(rotate, "", stream)
}

/// [`helvetica_page`] with `extra` entries in the page dictionary, a `/CropBox` say.
fn helvetica_page_with(rotate: u32, extra: &str, stream: &[u8]) -> ExtractArtifact {
    let widths: String = std::iter::repeat_n("500", 95).collect::<Vec<_>>().join(" ");
    let objects: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 300] /Rotate {rotate} {extra} \
             /Resources << /Font << /F1 5 0 R >> >> /Contents 4 0 R >>"
        )
        .into_bytes(),
        format!("<< /Length {} >>\nstream\n", stream.len())
            .into_bytes()
            .into_iter()
            .chain(stream.iter().copied())
            .chain(b"\nendstream".iter().copied())
            .collect(),
        format!(
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding \
             /FirstChar 32 /LastChar 126 /Widths [{widths}] >>"
        )
        .into_bytes(),
    ];
    let profile = Profile::default();
    let d = Document::open_bytes(&pdf_from_objects(&objects), &profile).expect("opens");
    ethos_parser_pdf::extract(&d, &profile).expect("extracts")
}

/// **A chart of rounded bars, named by a legend of dots, reads as its table** (decision #88),
/// through the whole extraction: each bar a pill — its ends half circles — each swatch a dot, and
/// a rounded bullet of a series' colour, beside a line of text, no swatch.
#[test]
fn rounded_bars_and_a_legend_of_dots_read_as_their_table() {
    // A pill from (x, 100) to (x + 20, y1), its ends half circles of radius 10.
    let pill = |x: f64, y1: f64| {
        let (r, k) = (10.0, 5.523);
        let (x1, y0) = (x + 20.0, 100.0);
        format!(
            "{x} {a} m {x} {b} l {x} {c} {d} {y1} {e} {y1} c {f} {y1} {x1} {c} {x1} {b} c \
             {x1} {a} l {x1} {g} {f} {y0} {e} {y0} c {d} {y0} {x} {g} {x} {a} c h f ",
            a = y0 + r,
            b = y1 - r,
            c = y1 - r + k,
            d = x + r - k,
            e = x + r,
            f = x + r + k,
            g = y0 + r - k,
        )
    };
    // A dot of radius 3 at (x, y).
    let dot = |x: f64, y: f64| {
        let k = 1.657;
        format!(
            "{a} {y} m {a} {u} {p} {t} {x} {t} c {q} {t} {b} {u} {b} {y} c \
             {b} {v} {q} {s} {x} {s} c {p} {s} {a} {v} {a} {y} c h f ",
            a = x + 3.0,
            b = x - 3.0,
            t = y + 3.0,
            s = y - 3.0,
            u = y + k,
            v = y - k,
            p = x + k,
            q = x - k,
        )
    };
    let text = |x: f64, y: f64, s: &str| format!("BT /F1 10 Tf {x} {y} Td ({s}) Tj ET ");
    let mut stream = String::new();
    for (k, cat) in ["North", "South", "East"].into_iter().enumerate() {
        let x = 40.0 + 45.0 * k as f64;
        let (ha, hb) = (30.0 + 10.0 * k as f64, 35.0 + 10.0 * k as f64);
        stream += &format!(
            "0 0 1 rg {}1 0.5 0 rg {}",
            pill(x, 100.0 + ha),
            pill(x + 20.0, 100.0 + hb)
        );
        stream += &text(x + 5.0, 103.0 + ha, ["11", "15", "19"][k]);
        stream += &text(x + 25.0, 103.0 + hb, ["14", "18", "22"][k]);
        stream += &text(x + 20.0 - 2.5 * cat.len() as f64, 88.0, cat);
    }
    stream += &format!("0 0 1 rg {}1 0.5 0 rg {}", dot(20.0, 60.0), dot(20.0, 48.0));
    stream += &text(28.0, 57.5, "2023");
    stream += &text(28.0, 45.5, "2024");
    // The bullet: a pill 8 points wide and 4 high, of the second series' colour.
    stream += "1 0.5 0 rg 102 58 m 106 58 l 107.1 58 108 58.9 108 60 c 108 61.1 107.1 62 106 62 c \
               102 62 l 100.9 62 100 61.1 100 60 c 100 58.9 100.9 58 102 58 c h f ";
    stream += &text(112.0, 57.5, "Most trust");
    let a = helvetica_page(0, stream.as_bytes());
    let tables: Vec<_> = a.pages[0]
        .tables
        .iter()
        .filter(|t| t.rule == ethos_parser_core::TABLE_DETECTION_CHARTS_V3)
        .collect();
    assert_eq!(tables.len(), 1, "{:?}", a.pages[0].tables);
    let t = tables[0];
    let grid: Vec<String> = (0..t.rows)
        .map(|r| {
            (0..t.columns)
                .map(|c| {
                    t.cells
                        .iter()
                        .find(|x| x.position.row == r && x.position.column == c)
                        .map_or("", |x| x.text.as_str())
                })
                .collect::<Vec<_>>()
                .join("|")
        })
        .collect();
    assert_eq!(
        grid,
        vec!["|2023|2024", "North|11|14", "South|15|18", "East|19|22"]
    );
}

/// **Bars stroked wide, named by a legend the page draws, read as their table** (decision #105),
/// through the whole extraction: each bar a vertical line stroked 20 points wide with round caps,
/// the legend's dots painted two thousandths off the bars' colours, and a copy of the legend in
/// the bars' exact colours, its names another language's, set where the page clips it away, as is
/// a second number on the first bar. A short line stroked with round caps in a series' colour,
/// beside a line of text, is no swatch.
#[test]
fn bars_stroked_wide_read_as_their_table_and_a_legend_clipped_away_names_nothing() {
    // A dot of radius 3 at (x, y).
    let dot = |x: f64, y: f64| {
        let k = 1.657;
        format!(
            "{a} {y} m {a} {u} {p} {t} {x} {t} c {q} {t} {b} {u} {b} {y} c \
             {b} {v} {q} {s} {x} {s} c {p} {s} {a} {v} {a} {y} c h f ",
            a = x + 3.0,
            b = x - 3.0,
            t = y + 3.0,
            s = y - 3.0,
            u = y + k,
            v = y - k,
            p = x + k,
            q = x - k,
        )
    };
    let text = |x: f64, y: f64, s: &str| format!("BT /F1 10 Tf {x} {y} Td ({s}) Tj ET ");
    // A bar from (x - 10, 100) to (x + 10, 100 + h): its line runs half a width short of each end.
    let bar = |x: f64, h: f64| format!("20 w 1 J {x} 110 m {x} {} l S ", 90.0 + h);
    let mut stream = String::new();
    for (k, cat) in ["North", "South", "East"].into_iter().enumerate() {
        let x = 50.0 + 60.0 * k as f64;
        let (ha, hb) = (30.0 + 10.0 * k as f64, 35.0 + 10.0 * k as f64);
        stream += &format!("0 0 1 RG {}1 0.5 0 RG {}", bar(x, ha), bar(x + 20.0, hb));
        stream += &text(x - 5.0, 103.0 + ha, ["11", "15", "19"][k]);
        stream += &text(x + 15.0, 103.0 + hb, ["14", "18", "22"][k]);
        stream += &text(x + 10.0 - 2.5 * cat.len() as f64, 88.0, cat);
    }
    stream += &format!(
        "0.002 0 0.998 rg {}1 0.502 0 rg {}",
        dot(20.0, 60.0),
        dot(20.0, 48.0)
    );
    stream += &text(28.0, 57.5, "2023");
    stream += &text(28.0, 45.5, "2024");
    stream += &format!(
        "q 0 70 600 600 re W n 0 0 1 rg {}1 0.5 0 rg {}{}{}Q ",
        dot(120.0, 60.0),
        dot(120.0, 48.0),
        text(128.0, 57.5, "Uno"),
        text(128.0, 45.5, "Dos")
    );
    stream += &format!("q 300 0 300 800 re W n {}Q ", text(45.0, 120.0, "99"));
    stream += "1 0.5 0 RG 8 w 1 J 100 60 m 106 60 l S ";
    stream += &text(112.0, 57.5, "Most trust");
    let a = helvetica_page(0, stream.as_bytes());
    let tables: Vec<_> = a.pages[0]
        .tables
        .iter()
        .filter(|t| t.rule == ethos_parser_core::TABLE_DETECTION_CHARTS_V3)
        .collect();
    assert_eq!(tables.len(), 1, "{:?}", a.pages[0].tables);
    let t = tables[0];
    let grid: Vec<String> = (0..t.rows)
        .map(|r| {
            (0..t.columns)
                .map(|c| {
                    t.cells
                        .iter()
                        .find(|x| x.position.row == r && x.position.column == c)
                        .map_or("", |x| x.text.as_str())
                })
                .collect::<Vec<_>>()
                .join("|")
        })
        .collect();
    assert_eq!(
        grid,
        vec!["|2023|2024", "North|11|14", "South|15|18", "East|19|22"]
    );
}

/// **A pie printing a number on each slice reads as its table** (decision #90), through the whole
/// extraction: each slice drawn from the centre with curves, its number on it, a legend of squares
/// set in rows under the pie and a title over it.
#[test]
fn a_pie_printing_its_numbers_reads_as_its_table() {
    let (cx, cy, r) = (100.0_f64, 180.0_f64, 40.0_f64);
    // A slice from `a0` to `a1` degrees, its arc in pieces of a quarter turn or less.
    let wedge = |a0: f64, a1: f64| {
        let mut path = format!("{cx} {cy} m ");
        let n = ((a1 - a0) / 90.0).ceil();
        for i in 0..n as usize {
            let t1 = (a0 + (a1 - a0) * i as f64 / n).to_radians();
            let t2 = (a0 + (a1 - a0) * (i + 1) as f64 / n).to_radians();
            let k = 4.0 / 3.0 * ((t2 - t1) / 4.0).tan() * r;
            let (x0, y0) = (cx + r * t1.cos(), cy + r * t1.sin());
            let (x3, y3) = (cx + r * t2.cos(), cy + r * t2.sin());
            if i == 0 {
                path += &format!("{x0:.2} {y0:.2} l ");
            }
            path += &format!(
                "{:.2} {:.2} {:.2} {:.2} {x3:.2} {y3:.2} c ",
                x0 - k * t1.sin(),
                y0 + k * t1.cos(),
                x3 + k * t2.sin(),
                y3 - k * t2.cos()
            );
        }
        path + "h f "
    };
    let text = |x: f64, y: f64, s: &str| format!("BT /F1 10 Tf {x} {y} Td ({s}) Tj ET ");
    let mut stream = String::new();
    stream += &format!("0 0 1 rg {}", wedge(90.0, 270.0));
    stream += &format!("1 0.5 0 rg {}", wedge(270.0, 378.0));
    stream += &format!("0 0.6 0 rg {}", wedge(18.0, 90.0));
    stream += &text(70.5, 176.5, "50%");
    stream += &text(110.3, 163.6, "30%");
    stream += &text(105.4, 194.3, "20%");
    stream += &text(85.0, 228.0, "Share");
    for (k, (fill, name)) in [
        ("0 0 1", "Alpha"),
        ("1 0.5 0", "Beta"),
        ("0 0.6 0", "Gamma"),
    ]
    .into_iter()
    .enumerate()
    {
        let y = 120.0 - 12.0 * k as f64;
        stream += &format!("{fill} rg 60 {y} 6 6 re f ");
        stream += &text(70.0, y + 1.0, name);
    }
    let a = helvetica_page(0, stream.as_bytes());
    let tables: Vec<_> = a.pages[0]
        .tables
        .iter()
        .filter(|t| t.rule == ethos_parser_core::TABLE_DETECTION_PIES_V1)
        .collect();
    assert_eq!(tables.len(), 1, "{:?}", a.pages[0].tables);
    let t = tables[0];
    let grid: Vec<String> = (0..t.rows)
        .map(|r| {
            (0..t.columns)
                .map(|c| {
                    t.cells
                        .iter()
                        .find(|x| x.position.row == r && x.position.column == c)
                        .map_or("", |x| x.text.as_str())
                })
                .collect::<Vec<_>>()
                .join("|")
        })
        .collect();
    assert_eq!(grid, vec!["|Share", "Alpha|50%", "Beta|30%", "Gamma|20%"]);
}

/// **Small multiples read as one table** (decision #91), through the whole extraction: two panels
/// of horizontal bars side by side share the category column at the left and the legend over it,
/// each panel titled; the titles span their panels' columns, and the legend names the first's.
#[test]
fn small_multiples_read_as_one_table() {
    let text = |x: f64, y: f64, s: &str| format!("BT /F1 10 Tf {x} {y} Td ({s}) Tj ET ");
    let mut stream = String::from("0 0 1 rg 10 240 6 6 re f 0 0.9 0.9 rg 50 240 6 6 re f ");
    stream += &text(18.0, 241.0, "2024");
    stream += &text(58.0, 241.0, "2022");
    for (x, title, values) in [
        (60.0, "North", [(10.0, 16.0), (20.0, 14.0)]),
        (130.0, "South", [(15.0, 20.0), (25.0, 19.0)]),
    ] {
        stream += &text(x, 226.0, title);
        for (r, (u, v)) in values.into_iter().enumerate() {
            let top = 220.0 - 30.0 * r as f64;
            stream += &format!(
                "0 0 1 rg {x} {} {} 8 re f 0 0.9 0.9 rg {x} {} {} 8 re f ",
                top - 8.0,
                2.0 * u,
                top - 17.0,
                2.0 * v
            );
            stream += &text(x + 2.0 * u + 2.0, top - 7.0, &format!("{u}"));
            stream += &text(x + 2.0 * v + 2.0, top - 16.0, &format!("{v}"));
        }
    }
    stream += &text(10.0, 208.5, "A");
    stream += &text(10.0, 178.5, "B");
    let a = helvetica_page(0, stream.as_bytes());
    let tables: Vec<_> = a.pages[0]
        .tables
        .iter()
        .filter(|t| t.rule == ethos_parser_core::TABLE_DETECTION_CHARTS_V3)
        .collect();
    assert_eq!(tables.len(), 1, "{:?}", a.pages[0].tables);
    let t = tables[0];
    let grid: Vec<String> = (0..t.rows)
        .map(|r| {
            (0..t.columns)
                .map(|c| {
                    t.cells
                        .iter()
                        .find(|x| x.position.row == r && x.position.column == c)
                        .map_or("", |x| x.text.as_str())
                })
                .collect::<Vec<_>>()
                .join("|")
        })
        .collect();
    assert_eq!(
        grid,
        vec![
            "|North||South|",
            "|2024|2022||",
            "A|10|16|15|20",
            "B|20|14|25|19"
        ]
    );
}

/// **Text a producer turns upright on a turned page advances along its line** (decision #61,
/// `docs/22-WORD-BOXES-SCOPE.md` §9 item 2's open half). A `/Rotate 90` page whose text matrix
/// turns its text a quarter back draws it upright. Measured along the text matrix's x alone, each
/// run advanced 0, and the Markdown projection, which reads the advance, set every run of the line
/// as a paragraph of its own. Its travel along the declared x is its advance, as it is its box's.
#[test]
fn text_turned_upright_on_a_turned_page_advances_along_its_line() {
    let a = helvetica_page(
        90,
        b"BT /F1 10 Tf 0 1 -1 0 60 50 Tm (AB) Tj 0 1 -1 0 60 60 Tm (CD) Tj ET",
    );
    let page = &a.pages[0].runs;
    assert_eq!(
        page.iter().map(|r| r.text.as_str()).collect::<Vec<_>>(),
        ["AB", "CD"]
    );
    for r in page {
        assert_eq!(
            r.locator.advance,
            Some(1000),
            "{}: two 5 pt glyphs along the declared x",
            r.text
        );
    }
    let profile = Profile::default();
    let rep = ethos_parser_pdf::to_representation(&a, &profile).expect("projects");
    let md = ethos_parser_core::to_markdown(
        &rep,
        &profile.parser_version,
        &profile.profile_sha256().unwrap(),
        &profile.markdown_rule,
    )
    .expect("projects")
    .markdown;
    assert_eq!(md.trim(), "ABCD", "one line, its runs abutting");
}

/// Markdown for one [`helvetica_page`].
fn page_markdown(rotate: u32, stream: &[u8]) -> String {
    let profile = Profile::default();
    let rep = ethos_parser_pdf::to_representation(&helvetica_page(rotate, stream), &profile)
        .expect("projects");
    ethos_parser_core::to_markdown(
        &rep,
        &profile.parser_version,
        &profile.profile_sha256().unwrap(),
        &profile.markdown_rule,
    )
    .expect("projects")
    .markdown
}

/// **A line drawn through text on a page read a quarter turn round strikes it** (review of
/// decision #155): read in its text's frame, a line drawn up the declared page is level.
#[test]
fn a_line_through_text_on_a_quarter_turned_page_strikes_it() {
    // Four lines set up the page, 48 characters: the page is read turned a quarter.
    let mut stream = String::from("BT /F1 10 Tf");
    for x in [100, 120, 140, 160] {
        stream.push_str(&format!(" 0 1 -1 0 {x} 50 Tm (Struck words) Tj"));
    }
    stream.push_str(" ET 97 49 m 97 111 l S");
    let md = page_markdown(0, stream.as_bytes());
    assert!(md.starts_with("~~Struck words~~"), "{md}");
    assert_eq!(md.matches("~~").count(), 2, "{md}");
}

/// **An outline stroked white or dashed strikes nothing** (review of decision #154): only a solid
/// line a reader sees marks a run, as a stroked segment does.
#[test]
fn an_outline_stroked_white_or_dashed_strikes_nothing() {
    let page = |paint: &str| {
        let stream = format!("BT /F1 10 Tf 50 100 Td (Struck) Tj ET {paint} 49 103 32 0.5 re S");
        page_markdown(0, stream.as_bytes())
    };
    assert_eq!(page("0 0 0 RG").trim(), "~~Struck~~", "solid black");
    assert_eq!(page("1 1 1 RG").trim(), "Struck", "white");
    assert_eq!(page("0 0 0 RG [2 2] 0 d").trim(), "Struck", "dashed");
}

/// **A travel off the declared x, or backward along it, keeps the value measured before any
/// rotation** (decision #61): text turned 30° on a quarter-turned page, which advances 5 pt along
/// the declared x and 8.66 along the text matrix's, and text mirrored by its CTM, which runs back.
#[test]
fn a_travel_off_the_declared_x_or_backward_keeps_its_unrotated_length() {
    let turned = helvetica_page(
        90,
        b"BT /F1 10 Tf 0.866025 0.5 -0.5 0.866025 60 50 Tm (AB) Tj ET",
    );
    assert_eq!(turned.pages[0].runs[0].locator.advance, Some(866));
    let mirrored = helvetica_page(
        0,
        b"-1 0 0 1 200 0 cm BT /F1 10 Tf 1 0 0 1 50 60 Tm (AB) Tj ET",
    );
    assert_eq!(mirrored.pages[0].runs[0].text, "AB");
    assert_eq!(mirrored.pages[0].runs[0].locator.advance, Some(1000));
}

/// **A page states the box a viewer shows** (decision #62): a `/CropBox` narrower than the media
/// box, in the declared system — turned with the page — and no box where the page shows the whole
/// of its media box. Every coordinate stays in the media box's frame.
#[test]
fn a_page_that_crops_states_the_box_a_viewer_shows() {
    let a = extract_ok(engine_fx("crop-box-smaller-than-media"));
    let visible = a.pages[0].visible.expect("the fixture crops");
    assert_eq!(
        [visible.x0, visible.y0, visible.x1, visible.y1],
        [5000, 5000, 25000, 15000],
        "/CropBox [50 50 250 150] on /MediaBox [0 0 300 200], top-left"
    );
    let rep = ethos_parser_pdf::to_representation(&a, &Profile::default()).expect("seals");
    assert_eq!(
        rep.payload().pages[0]
            .visible
            .map(|v| [v.x0(), v.y0(), v.x1(), v.y1()]),
        Some([5000, 5000, 25000, 15000])
    );

    let turned = helvetica_page_with(
        90,
        "/CropBox [20 30 180 270]",
        b"BT /F1 10 Tf 60 60 Td (AB) Tj ET",
    );
    let page = &turned.pages[0];
    assert_eq!((page.width, page.height), (30000, 20000));
    let visible = page.visible.expect("it crops");
    assert_eq!(
        [visible.x0, visible.y0, visible.x1, visible.y1],
        [3000, 2000, 27000, 18000],
        "a quarter turn lays user y along the declared x"
    );

    let whole = helvetica_page(0, b"BT /F1 10 Tf 60 60 Td (AB) Tj ET");
    assert_eq!(whole.pages[0].visible, None);
    let cropped_to_itself = helvetica_page_with(
        0,
        "/CropBox [0 0 200 300]",
        b"BT /F1 10 Tf 60 60 Td (AB) Tj ET",
    );
    assert_eq!(cropped_to_itself.pages[0].visible, None);
}

#[test]
fn unrotated_pages_report_rotation_zero() {
    let a = extract_ok(conformance("synthetic/simple-text/document.pdf"));
    assert_eq!(a.pages[0].rotation, 0);
}

// -------------------------------------------------------------------------------------------
// 9. Hostile xref
// -------------------------------------------------------------------------------------------

#[test]
fn the_hostile_xref_fixture_is_repaired_and_extracts_its_real_content() {
    let profile = Profile::default();
    let path = conformance("synthetic/table-regular-grid/document.pdf");

    // v0 refused this: 19-byte xref entries where PDF 32000-1 §7.5.4 requires 20. v0.1 repairs
    // that one class (docs/01-CONTRACT.md §12), so the document now yields its real content.
    let doc = Document::open(&path, &profile).expect("v0.1 repairs the 19-byte xref class");
    assert_eq!(doc.xref_entries_padded(), Some(6));

    let a = ethos_parser_pdf::extract(&doc, &profile).expect("and then extracts normally");
    let texts: Vec<&str> = runs(&a).iter().map(|r| r.text.as_str()).collect();
    assert_eq!(
        texts,
        vec!["Name", "Score", "Alpha", "10", "Beta", "12"],
        "the repaired document must yield the text it actually contains — a repair that \
         produced plausible-but-different content would be far worse than the refusal it replaced"
    );

    // The repair is on the wire, not just in the parser.
    let codes: Vec<&str> = a
        .assurance
        .limitations
        .iter()
        .map(|l| l.code.as_str())
        .collect();
    assert!(
        codes.contains(&ethos_parser_pdf::limitations::XREF_ENTRY_PADDED),
        "a repaired open must declare itself: {codes:?}"
    );

    // This is a table document with NO ruling lines — its grid is text position alone. v1-S1
    // found nothing here and declared `unruled-tables-not-detected`; v1-S2 ships the alignment
    // rule, so the table IS found and that limitation is **gone rather than reworded**. A
    // limitation that outlives the gap it describes is worse than none, because a reader acts
    // on it.
    assert!(
        !codes.contains(&"unruled-tables-not-detected"),
        "v1-S2 detects this document's table, so the ruled-only limitation must be absent: \
         {codes:?}"
    );
    assert!(
        !codes.contains(&ethos_parser_core::codes::TABLES_NOT_EXTRACTED),
        "the false-capability partner is gone now that tables are detected: {codes:?}"
    );
    // The leftover that IS still true: a grid stroked as bare ruling lines is not read as ruled.
    assert!(
        codes.contains(&ethos_parser_core::codes::UNDRAWN_TABLE_EDGES_NOT_SUPPLIED),
        "the narrowed leftover must still be declared: {codes:?}"
    );

    // And the table itself: the S2 golden. Six `Tm`/`Tj` pairs, zero path operators, 3x2.
    let tables: Vec<_> = a.pages.iter().flat_map(|p| p.tables.iter()).collect();
    assert_eq!(tables.len(), 1, "the alignment rule must find this grid");
    let t = tables[0];
    assert_eq!((t.rows, t.columns), (3, 2));
    assert_eq!(
        t.rule,
        ethos_parser_core::TABLE_DETECTION_UNRULED_V1,
        "which rule fired is on the table, not inferred from the profile"
    );
}

/// **Bytes appended past `%%EOF`, past `lopdf`'s 512-byte search window** (decision #177).
///
/// `lopdf` finds the trailer by searching the file's **last 512 bytes** for `%%EOF`
/// (`reader.rs::get_xref_start`). Appended bytes that push `%%EOF` out of that window hide the
/// cross-reference table from it entirely, and the document is refused `failed parsing cross
/// reference table: invalid start value` — a document PDF 32000-1 §7.5.5 says is intact, because
/// nothing after `%%EOF` is part of it. Measured on a real document: 946 bytes of an HTML error
/// page appended to a conforming PDF, which `qpdf --check` passes without a warning.
///
/// The three cases this pins are the whole of the repair's contract:
///
/// | Tail | Loads as written | Trimmed |
/// | --- | --- | --- |
/// | none | yes | no — nothing to trim |
/// | 34 bytes | yes | **no — the repair is a fallback and never touches a document that loads** |
/// | 1024 bytes | no | yes, and the text is the untrimmed document's, byte for byte |
///
/// The middle row is the one that proves the blast radius. A trim that fired on any document that
/// already parses could move output on a corpus; this one cannot be reached from the success path
/// at all, so the 91 `junk-after-eof` survivors in `tests/robustness.rs` stay survivors for the
/// reason they always did, and the engine now earns the same answer past the window too.
#[test]
fn trailing_bytes_past_the_eof_window_are_trimmed_and_the_content_is_unchanged() {
    let profile = Profile::default();
    let original = std::fs::read(engine_fx("show-text-quote-operators")).expect("fixture reads");

    let texts = |doc: &Document| -> Vec<String> {
        let a = ethos_parser_pdf::extract(doc, &profile).expect("extracts");
        runs(&a).iter().map(|r| r.text.clone()).collect()
    };

    // The reference: the document as written.
    let clean = Document::open_bytes(&original, &profile).expect("the fixture opens");
    assert_eq!(
        clean.bytes_trimmed_after_eof(),
        None,
        "there is nothing to trim"
    );
    let want = texts(&clean);
    assert!(!want.is_empty(), "the reference must actually carry text");

    // 34 bytes — `tests/robustness.rs`'s `junk-after-eof` — leave `%%EOF` inside the window.
    let mut small = original.clone();
    small.extend_from_slice(&[b'x'; 34]);
    let small_doc = Document::open_bytes(&small, &profile).expect("34 bytes still open");
    assert_eq!(
        small_doc.bytes_trimmed_after_eof(),
        None,
        "a document that loads as written is NEVER trimmed: `repair_and_reload` is reached only \
         after `load` has already failed, and that is what bounds this repair's blast radius"
    );
    assert_eq!(texts(&small_doc), want);

    // 1024 bytes push it out, and the trim brings the same document back.
    let mut big = original.clone();
    big.extend_from_slice(&[b'x'; 1024]);
    let big_doc = Document::open_bytes(&big, &profile).expect("decision #177 trims the tail");
    assert_eq!(big_doc.bytes_trimmed_after_eof(), Some(1024));
    assert_eq!(
        texts(&big_doc),
        want,
        "the trimmed document must yield the untrimmed document's text — a repair that produced \
         plausible-but-different content would be far worse than the refusal it replaced"
    );

    // Declared on the wire, and bound to the bytes the caller holds rather than the trimmed ones.
    let a = ethos_parser_pdf::extract(&big_doc, &profile).expect("extracts");
    let codes: Vec<&str> = a
        .assurance
        .limitations
        .iter()
        .map(|l| l.code.as_str())
        .collect();
    assert!(
        codes.contains(&ethos_parser_pdf::limitations::TRAILING_BYTES_TRIMMED),
        "a trimmed open must declare itself: {codes:?}"
    );
    assert_eq!(
        big_doc.source_sha256().hex(),
        ethos_parser_core::sha256_hex_bytes(&big),
        "the artifact binds to the file on disk, not to the bytes the repair parsed"
    );
    assert_eq!(big_doc.byte_len(), big.len());

    // And a profile that refuses the repair still refuses this document.
    let refuses = Profile {
        xref_repair: ethos_parser_core::XrefRepair::Refuse,
        ..Profile::default()
    };
    let e = Document::open_bytes(&big, &refuses).expect_err("not under a refusing profile");
    assert_eq!(e.code(), "malformed", "{e}");

    // A profile naming the OLDER policy gets the pad alone, so this document is still refused
    // there. The id kept its spelling precisely so it could keep its meaning.
    let pad_only = Profile {
        xref_repair: ethos_parser_core::XrefRepair::Pad19To20V1,
        ..Profile::default()
    };
    let e = Document::open_bytes(&big, &pad_only).expect_err("the older policy does not trim");
    assert_eq!(e.code(), "malformed", "{e}");
}

/// **A document needing BOTH bounded repairs gets both, and declares both** (decision #177).
///
/// The 19-byte fixture with a tail appended past the search window. Neither repair alone
/// produces loadable bytes — the pad leaves the tail, the trim leaves the 19-byte entries — and
/// `tests/robustness.rs` found exactly this when the trim was offered second: one corpus
/// document stopped surviving `junk-after-eof`. The trim runs first because bytes past `%%EOF`
/// are not part of the document, so the pad's five preconditions, every one of them about the
/// end of the file, are judged against the file its writer actually ended.
#[test]
fn a_document_needing_both_bounded_repairs_gets_both_and_declares_both() {
    let profile = Profile::default();
    let original = std::fs::read(conformance("synthetic/table-regular-grid/document.pdf"))
        .expect("fixture reads");

    let mut both = original.clone();
    both.extend_from_slice(&[b'x'; 1024]);

    let doc = Document::open_bytes(&both, &profile).expect("both repairs apply, in order");
    assert_eq!(doc.bytes_trimmed_after_eof(), Some(1024));
    assert_eq!(
        doc.xref_entries_padded(),
        Some(6),
        "the pad must still find its six entries after the trim — if the trim moved a byte any \
         offset points at, this is where it would show"
    );

    let a = ethos_parser_pdf::extract(&doc, &profile).expect("extracts");
    let texts: Vec<&str> = runs(&a).iter().map(|r| r.text.as_str()).collect();
    assert_eq!(
        texts,
        vec!["Name", "Score", "Alpha", "10", "Beta", "12"],
        "and the content is the fixture's own, not a plausible rearrangement of it"
    );

    let codes: Vec<&str> = a
        .assurance
        .limitations
        .iter()
        .map(|l| l.code.as_str())
        .collect();
    for want in [
        ethos_parser_pdf::limitations::XREF_ENTRY_PADDED,
        ethos_parser_pdf::limitations::TRAILING_BYTES_TRIMMED,
    ] {
        assert!(
            codes.contains(&want),
            "two repairs fired, so both must be declared; `{want}` is missing from {codes:?}"
        );
    }
}

/// **One profile from the open to the representation** (review 2026-09-26). The open decides
/// whether the repair runs, so the hostile document opened under it and extracted under a profile
/// that refuses it named the refusing profile while carrying `xref-entry-padded`. And
/// `to_representation` took the record's identity from the extract and its backend from its own
/// argument, so the sealed record could describe a run nobody made.
#[test]
fn the_library_binds_one_profile_from_open_to_representation() {
    let repairs = Profile::default();
    let refuses = Profile {
        xref_repair: ethos_parser_core::XrefRepair::Refuse,
        ..Profile::default()
    };
    let doc = Document::open(
        &conformance("synthetic/table-regular-grid/document.pdf"),
        &repairs,
    )
    .expect("repaired");
    let e = ethos_parser_pdf::extract(&doc, &refuses).expect_err("not under a refusing profile");
    assert_eq!(e.code(), "malformed", "{e}");
    assert!(e.to_string().contains("`xref_repair`"), "{e}");

    let extract = ethos_parser_pdf::extract(&doc, &repairs).expect("one profile");
    let budget = Profile {
        page_budget: ethos_parser_core::PageBudget::AtMost(1),
        ..Profile::default()
    };
    let e = ethos_parser_pdf::to_representation(&extract, &budget).expect_err("another profile");
    assert_eq!(e.code(), "malformed", "{e}");
    ethos_parser_pdf::to_representation(&extract, &repairs).expect("its own profile");
}

// -------------------------------------------------------------------------------------------
// 10. Determinism
// -------------------------------------------------------------------------------------------

/// Every fixture that opens extracts to identical bytes twice.
#[test]
fn extraction_is_byte_identical_across_runs() {
    let mut checked = 0;
    for f in manifest()["fixtures"].as_array().expect("fixtures") {
        let root = f["root"].as_str().expect("root");
        let rel = f["path"].as_str().expect("path");
        let path = path_in(root, rel);

        let profile = Profile::default();
        let Ok(doc) = Document::open(&path, &profile) else {
            continue; // fixtures that do not open are covered by their own tests
        };
        let (Ok(a), Ok(b)) = (
            ethos_parser_pdf::extract(&doc, &profile),
            ethos_parser_pdf::extract(&doc, &profile),
        ) else {
            continue;
        };
        assert_eq!(
            a.to_canonical_bytes().unwrap(),
            b.to_canonical_bytes().unwrap(),
            "{rel}: two extracts must produce identical bytes"
        );
        checked += 1;
    }
    assert!(
        checked >= 10,
        "expected to check many fixtures, checked {checked}"
    );
}

// -------------------------------------------------------------------------------------------
// 11. Every run carries a native locator
// -------------------------------------------------------------------------------------------

#[test]
fn every_run_carries_a_native_locator() {
    let mut total = 0;
    let mut extracted = 0usize;
    let mut fixtures = 0usize;
    for f in manifest()["fixtures"].as_array().expect("fixtures") {
        fixtures += 1;
        let path = path_in(f["root"].as_str().unwrap(), f["path"].as_str().unwrap());
        let profile = Profile::default();
        // Two deliberate skips: the corpus contains documents this profile refuses to open and
        // documents it opens but cannot extract, and both are correct outcomes rather than
        // failures. What was missing is any record of how many got through — see the floor below.
        let Ok(doc) = Document::open(&path, &profile) else {
            continue;
        };
        let Ok(a) = ethos_parser_pdf::extract(&doc, &profile) else {
            continue;
        };
        extracted += 1;
        for r in a.runs() {
            assert!(r.locator.page >= 1, "page numbers are 1-based");
            assert!(
                r.locator.page <= a.page_count,
                "a locator must point inside the document"
            );
            assert_eq!(r.derivation, DerivationClass::Extracted);
            total += 1;
        }
    }

    // **The old floor counted the wrong thing.** `total > 10` counts *runs*, and one small
    // fixture produces more than ten of them — so fifty-four of the fifty-five could have stopped
    // opening or stopped extracting and this gate, which `.github/workflows/ci.yml`'s
    // `v0-locators` names and `docs/history/03-V0-SCOPE.md` §5 cites, would have stayed green on the
    // strength of one document. The quantity that matters is how many fixtures reached the
    // assertions, and forty-four do at v2-S13.1 — the same forty-four
    // `an_injected_unknown_operator_stops_the_parse` counts in `tests/robustness.rs`.
    assert!(
        fixtures >= 50,
        "the manifest listed only {fixtures} fixture(s); fifty-five is the number at v2-S13.1"
    );
    assert!(
        extracted >= 40,
        "only {extracted} of {fixtures} fixture(s) opened and extracted; forty-four is the number \
         at v2-S13.1, and a corpus that quietly stopped extracting is what this floor exists for"
    );
    assert!(total > 10, "expected runs across the corpus, got {total}");
}

// -------------------------------------------------------------------------------------------
// 12. Single load — classify and extract share one handle
// -------------------------------------------------------------------------------------------

/// One `Document`, two stages, no reopen.
///
/// A correctness rule before a performance one: two loads can disagree, and a classifier that saw
/// a different object graph from the extractor is a silent divergence with no diagnostic.
#[test]
fn classify_and_extract_share_one_open_document() {
    let profile = Profile::default();
    let path = conformance("synthetic/two-lines/document.pdf");

    let doc = Document::open(&path, &profile).expect("opens once");

    let c = ethos_parser_pdf::classify(&doc, &profile).expect("classifies");
    let e = ethos_parser_pdf::extract(&doc, &profile).expect("extracts from the same handle");

    assert_eq!(
        c.page_count, e.page_count,
        "both stages see the same document"
    );
    assert_eq!(
        c.source.sha256, e.source.sha256,
        "and bind to the same source bytes"
    );
    assert_eq!(c.pages_with_text, 1);
    assert_eq!(e.runs().count(), 2);

    // Order does not matter either.
    let e2 = ethos_parser_pdf::extract(&doc, &profile).expect("extracts again");
    let c2 = ethos_parser_pdf::classify(&doc, &profile).expect("classifies again");
    assert_eq!(
        e2.to_canonical_bytes().unwrap(),
        e.to_canonical_bytes().unwrap()
    );
    assert_eq!(
        c2.to_canonical_bytes().unwrap(),
        c.to_canonical_bytes().unwrap()
    );
}

// -------------------------------------------------------------------------------------------
// 13. No confidence
// -------------------------------------------------------------------------------------------

#[test]
fn no_confidence_in_any_extract_artifact() {
    for path in [
        conformance("synthetic/simple-text/document.pdf"),
        conformance("synthetic/ligature-fi-embedded-font/document.pdf"),
        engine_fx("measured-ink-box"),
    ] {
        let a = extract_ok(path);
        let json = String::from_utf8(a.to_canonical_bytes().unwrap()).unwrap();
        let lower = json.to_ascii_lowercase();
        for banned in ["confidence", "\"score\"", "quality", "is_good"] {
            assert!(
                !lower.contains(banned),
                "`{banned}` appears in an extract artifact"
            );
        }
    }
}

#[test]
fn no_confidence_in_the_extract_source_modules() {
    let src_dir = repo_root().join("crates/ethos-parser-pdf/src");
    // Named rather than derived, because the rule is about the extract path specifically and not
    // about the crate. That makes the list a liability of its own: a module renamed out from
    // under it is a module this stops checking, in silence and with no offender to report. So
    // every name is asserted to still resolve, the same way `NAME_READING_EXEMPTIONS` in
    // `crates/ethos-parser-cli/tests/no_format_cli.rs` asserts every exemption still matches something.
    const EXTRACT_MODULES: [&str; 6] = [
        "extract.rs",
        "nodes.rs",
        "content.rs",
        "fonts.rs",
        "metrics.rs",
        "text_state.rs",
    ];

    let mut hits = Vec::new();
    let mut seen = Vec::new();
    let mut lines = 0usize;
    for entry in std::fs::read_dir(&src_dir).expect("src readable") {
        let path = entry.expect("entry").path();
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        if !EXTRACT_MODULES.contains(&name.as_str()) {
            continue;
        }
        seen.push(name.clone());
        let src = std::fs::read_to_string(&path).expect("readable");
        for (n, line) in src.lines().enumerate() {
            lines += 1;
            if line.trim_start().starts_with("//") {
                continue;
            }
            if line.to_ascii_lowercase().contains("confidence") {
                hits.push(format!("{name}:{}", n + 1));
            }
        }
    }

    seen.sort();
    let mut expected: Vec<String> = EXTRACT_MODULES.iter().map(|m| (*m).to_string()).collect();
    expected.sort();
    assert_eq!(
        seen, expected,
        "the extract path this rule covers and the files that exist have diverged. A module \
         named here and missing from `crates/ethos-parser-pdf/src` is a module nothing scans, and an \
         empty hit list says exactly as much about it as a clean one would."
    );
    assert!(
        lines >= 3_800,
        "only {lines} line(s) scanned across the extract modules; 4,267 is the number at \
         v2-S13.1, so this says the files were found and not read"
    );
    assert!(hits.is_empty(), "`confidence` in extract code: {hits:?}");
}

// -------------------------------------------------------------------------------------------
// 14. c14n round trip and identity
// -------------------------------------------------------------------------------------------

#[test]
fn the_artifact_round_trips_through_c14n() {
    let a = extract_ok(conformance("synthetic/two-columns/document.pdf"));
    let bytes = a.to_canonical_bytes().expect("canonical");
    let back: ExtractArtifact = serde_json::from_slice(&bytes).expect("reparses");
    assert_eq!(back, a);
    assert_eq!(back.to_canonical_bytes().unwrap(), bytes, "idempotent");
}

#[test]
fn the_artifact_carries_a_full_identity_envelope() {
    let a = extract_ok(conformance("synthetic/simple-text/document.pdf"));
    assert_eq!(
        a.identity.artifact_type,
        ethos_parser_pdf::EXTRACT_ARTIFACT_TYPE
    );
    assert_eq!(
        a.identity.schema_version,
        ethos_parser_pdf::EXTRACT_SCHEMA_VERSION
    );
    assert_eq!(
        a.identity.profile_sha256,
        Profile::default().profile_sha256().unwrap()
    );
    assert_eq!(
        a.reading_order_rule,
        ethos_parser_core::READING_ORDER_RULE_V5
    );
    assert_eq!(a.source.media_type, "application/pdf");
}

/// **The S5 gate.** `two-columns` reads column-major, and the rule id says which rule did it.
///
/// # This golden was reversed, deliberately, and this is the note saying so
///
/// Through v1-S4 this test asserted `["Right top", "Right bottom", "Left top", "Left bottom"]` —
/// the content-stream order — and called it *"visibly wrong reading order, and honest about it"*.
/// That was the right thing to assert while `single-column-v1` was the rule, because the
/// alternative on offer flipped on `min_lines < 15` and a one-line edit reordered a page.
///
/// v1-S5 replaced the honesty with a rule, so the golden reverses. The claim is no longer *"this
/// comes out wrong and we say so"* but *"this comes out right, and here is the rule that did
/// it"*. Nothing was quietly fixed: the profile hash moved, `reading_order_rule` is a different
/// string, and an artifact from either side of the change announces which one it is.
///
/// # Geometry decides, not the strings
///
/// The runs are named "Left" and "Right", and a test that trusted those names would pass on a
/// document whose labels lied. The origins are what is asserted against: the left column really
/// is at the lesser x, and the expected sequence is derived from that.
#[test]
fn two_columns_reads_column_major_under_the_new_rule() {
    let a = extract_ok(conformance("synthetic/two-columns/document.pdf"));
    let r = runs(&a);

    // Geometry first. Two x positions, two y positions, four runs — a 2x2 arrangement whose
    // left column is the lesser x, measured rather than taken from the text.
    let mut xs: Vec<i64> = r.iter().map(|x| x.locator.origin_x).collect();
    xs.sort_unstable();
    xs.dedup();
    assert_eq!(xs.len(), 2, "two columns of origins");
    let (left_x, right_x) = (xs[0], xs[1]);
    // Comfortably past `gutter-columns-v1`'s twelve-point floor, asserted from outside the crate
    // where that constant is not visible. The number is here so the fixture cannot drift into
    // testing nothing — a two-column fixture whose columns crept together would still pass a
    // test that only checked the strings.
    assert!(
        right_x - left_x >= 1_200,
        "the fixture's columns are {left_x} and {right_x}, which is under the rule's floor — \
         this fixture would no longer exercise a column cut"
    );

    // Column-major: within the left band top to bottom, then the right band. Built from the
    // origins, so if the fixture's labels ever stopped matching its geometry this expectation
    // follows the geometry.
    let mut want: Vec<(i64, i64)> = r
        .iter()
        .map(|x| (x.locator.origin_x, x.locator.origin_y))
        .collect();
    want.sort_unstable();
    let got: Vec<(i64, i64)> = r
        .iter()
        .map(|x| (x.locator.origin_x, x.locator.origin_y))
        .collect();
    assert_eq!(got, want, "left column top-to-bottom, then right column");

    // And the strings, so a reader of this file can see what that means.
    let texts: Vec<&str> = r.iter().map(|x| x.text.as_str()).collect();
    assert_eq!(
        texts,
        vec!["Left top", "Left bottom", "Right top", "Right bottom"],
        "the content stream writes the right column FIRST; `gutter-columns-v1` reads the page \
         instead of the stream"
    );

    assert_eq!(
        a.reading_order_rule,
        ethos_parser_core::READING_ORDER_RULE_V5
    );
    assert_ne!(
        a.reading_order_rule,
        ethos_parser_core::READING_ORDER_RULE_V0
    );

    // Still not a table. S2's discriminator is asserted properly in its own test; this is the
    // cheap guard that nobody "fixed" two-columns by making it a 2x2 grid.
    assert!(a.pages.iter().all(|p| p.tables.is_empty()));
}

/// **The anti-cliff pair, over real PDF bytes** (v1-S5 decision 2).
///
/// pdf-inspector decides multi-column on `min_lines < 15`: fourteen lines on a page come out
/// row-interleaved and fifteen come out column-major, so a one-line edit reorders the whole
/// document (`docs/history/03-V0-SCOPE.md` §3.2). These two fixtures are that edit. They are the same
/// page but for one line in the left column, they sit on either side of that boundary, and they
/// must read the same way.
///
/// **A port of the line-count rule fails here and nowhere else.** Every other fixture in the
/// corpus is far from fourteen lines; this pair exists to be the place where a tally-based rule
/// gives itself away.
#[test]
fn one_added_line_does_not_reorder_the_page() {
    let read = |name: &str| -> Vec<String> {
        let a = extract_ok(engine_fx(name));
        assert_eq!(
            a.reading_order_rule,
            ethos_parser_core::READING_ORDER_RULE_V5
        );
        assert!(
            a.pages.iter().all(|p| p.tables.is_empty()),
            "{name} must not be read as a table, or the runs become one atom and this test \
             stops exercising the column cut"
        );
        runs(&a).iter().map(|r| r.text.clone()).collect()
    };

    // Fourteen lines: seven per column. The stream writes R1..R7 before L1..L7.
    assert_eq!(
        read("two-column-14-lines"),
        vec!["L1", "L2", "L3", "L4", "L5", "L6", "L7", "R1", "R2", "R3", "R4", "R5", "R6", "R7"],
    );

    // Fifteen lines: the same page with `L8` added. Same rule, same shape of answer. A rule that
    // flipped at fifteen would produce a row-interleaved order for exactly one of these two.
    assert_eq!(
        read("two-column-15-lines"),
        vec![
            "L1", "L2", "L3", "L4", "L5", "L6", "L7", "L8", "R1", "R2", "R3", "R4", "R5", "R6",
            "R7"
        ],
    );
}

/// **S2 × S5.** Reordering a two-column page does not make it a table.
///
/// This is the interaction `docs/history/09-V1-MILESTONES.md` S5 decision 7 names. Before this slice,
/// `two-columns` was refused by the alignment rule because its runs arrived right-column-first,
/// which is not row-major. The reordering could have looked like a fix for that — and it is not
/// one. Column-major is `Left top, Left bottom, Right top, Right bottom`; row-major would be
/// `Left top, Right top, Left bottom, Right bottom`. They are different sequences, the emission
/// is still not row-major, and the precondition still refuses.
///
/// The test would fail if someone "fixed" two-columns by turning it into a 2x2 table.
#[test]
fn a_reordered_two_column_page_is_still_not_a_row_major_table() {
    let a = extract_ok(conformance("synthetic/two-columns/document.pdf"));

    assert!(
        a.pages.iter().all(|p| p.tables.is_empty()),
        "two-columns is geometrically a 2x2 and is still NOT a table: the alignment rule wants \
         row-major emission and this page has never had it"
    );

    // The order really is column-major and really is not row-major. Spelled out because the two
    // are easy to confuse and only one of them satisfies the detector's precondition.
    let texts: Vec<&str> = runs(&a).iter().map(|r| r.text.as_str()).collect();
    assert_eq!(
        texts,
        vec!["Left top", "Left bottom", "Right top", "Right bottom"],
    );
    assert_ne!(
        texts,
        vec!["Left top", "Right top", "Left bottom", "Right bottom"],
        "that sequence is row-major, and if the runs ever arrived in it the alignment rule would \
         accept this page as a 2x2 table — which would be a fabricated grid, not a reading order"
    );

    // And the refusal is declared rather than silent, exactly as S2 left it.
    let codes: Vec<&str> = a
        .assurance
        .limitations
        .iter()
        .map(|l| l.code.as_str())
        .collect();
    assert!(
        codes.contains(&ethos_parser_core::codes::UNRULED_TABLE_CANDIDATE_REFUSED),
        "the alignment rule built a candidate here and refused it; that refusal is a disclosure \
         and must survive the reordering: {codes:?}"
    );
}

/// **Tables are atoms** (v1-S5 decision 6), asserted where it would actually break.
///
/// `table-regular-grid` has two columns of text 108 points apart — comfortably past the reading
/// -order rule's gutter floor. Loose on a page, those runs would be cut into two columns and read
/// down each one. Inside an accepted table they are one object: they keep the order they were
/// concatenated in, so every cell's text still matches the runs the cell names.
#[test]
fn a_detected_table_is_not_shredded_into_columns_by_the_reading_order_rule() {
    for (name, path) in [
        (
            "table-regular-grid",
            conformance("synthetic/table-regular-grid/document.pdf"),
        ),
        ("ruled-table-grid", engine_fx("ruled-table-grid")),
        ("both-table-rules", engine_fx("both-table-rules")),
    ] {
        let a = extract_ok(path);
        for page in &a.pages {
            for t in &page.tables {
                for c in &t.cells {
                    // The indices were remapped through the reordering; this is the check that
                    // they were remapped correctly. A cell pointing at the wrong runs would
                    // claim text it does not contain, and nothing else on the artifact would say
                    // so.
                    let from_runs: String = c
                        .run_indices
                        .iter()
                        .map(|i| page.runs[*i].text.as_str())
                        .collect();
                    assert_eq!(
                        from_runs, c.text,
                        "{name}: cell {:?} names runs whose text is not its text — the reading \
                         -order permutation did not reach `run_indices`",
                        c.position
                    );
                    // Fabrication-0, restated: every character of a cell came from a run.
                    assert!(
                        c.run_indices.iter().all(|i| *i < page.runs.len()),
                        "{name}: a cell points past the end of the run list"
                    );
                }
            }
        }
    }
}

/// **Ordinals are the reading order, not a second opinion about it** (v1-S5 decision 4).
///
/// The projection assigns `ordinal` from array position, so this asserts the thing that would
/// break if anyone reintroduced a parallel index: on the one fixture where array order and
/// stream order genuinely differ, the ordinals still run 1, 2, 3, 4 down the list, and the span
/// ids run with them.
#[test]
fn ordinals_and_ids_follow_the_reading_order_on_a_reordered_page() {
    let a = extract_ok(conformance("synthetic/two-columns/document.pdf"));
    let r = runs(&a);
    let ids: Vec<&str> = r.iter().map(|x| x.id.as_str()).collect();
    assert_eq!(
        ids,
        vec!["s1", "s2", "s3", "s4"],
        "span ids are laid over the reading order, so `s1` is the first run a human should read \
         — not the first one the content stream drew"
    );

    let rep = ethos_parser_pdf::to_representation(&a, &Profile::default()).expect("projects");
    let page: Vec<(u32, &str)> = rep
        .payload()
        .nodes
        .iter()
        .filter(|n| n.kind == ethos_parser_core::NodeKind::TextRun)
        .map(|n| (n.ordinal, n.text.as_str()))
        .collect();
    assert_eq!(
        page,
        vec![
            (1, "Left top"),
            (2, "Left bottom"),
            (3, "Right top"),
            (4, "Right bottom")
        ],
        "ordinal is monotone in the node list, and the node list is the reading order"
    );
}

/// The M3 `not_decoded` gaps, now carried as limitations.
///
/// M4 absorbed the list rather than leaving it beside the capability block: a reviewer reading an
/// artifact should find every declared gap in one place and one shape, not two vocabularies whose
/// relationship they have to work out.
#[test]
fn undecodable_gaps_are_declared_rather_than_silent() {
    // Not the Helvetica document any more: decision #22 answers that one from `vendor/afm/`, so
    // it no longer declares `font-widths-absent` at all.
    let a = extract_ok(engine_fx("absent-font-widths"));
    let codes: Vec<&str> = a
        .assurance
        .limitations
        .iter()
        .map(|l| l.code.as_str())
        .collect();

    assert!(
        codes.contains(&ethos_parser_pdf::limitations::FONT_WIDTHS_ABSENT),
        "/ArialMT carries no /Widths and is not a face `vendor/afm/` may answer for — the gap \
         must be declared: {codes:?}"
    );
    assert!(
        codes.contains(&ethos_parser_pdf::limitations::FORM_XOBJECT_TEXT_NOT_DESCENDED),
        "text inside form XObjects is not descended into, and that is declared: {codes:?}"
    );
    for l in &a.assurance.limitations {
        assert!(l.detail.len() > 40, "`{}` needs a real reason", l.code);
    }
}

#[test]
fn an_absent_advance_is_absent_not_zero() {
    // /ArialMT, which decision #22 deliberately refuses to supply metrics for. A Helvetica
    // document reaches a MEASURED advance here now, which is the point of that decision.
    let a = extract_ok(engine_fx("absent-font-widths"));
    let r = runs(&a)[0];
    assert_eq!(
        r.locator.advance, None,
        "no /Widths means the advance is unknown, and unknown is what it says"
    );
    // The origin is unaffected — it comes from the content stream, not the font.
    assert_eq!(r.locator.origin_x, 7200);
    assert_eq!(r.locator.origin_y, 7200);
}

// -------------------------------------------------------------------------------------------
// v0.1 — broken font encodings are limitations, never mojibake (parity checklist P10)
// -------------------------------------------------------------------------------------------

/// **A font that cannot map a code loses its run, and says so.**
///
/// The failure this replaces was not subtle: through v0 one unmappable glyph anywhere refused the
/// whole document, so a page with a single bad code yielded nothing at all. The failure it
/// *refuses to introduce* is the one every other reader has — emitting the base encoding's
/// characters for codes `/Differences` remapped, producing text the document does not contain
/// inside a perfectly well-formed artifact.
#[test]
fn a_broken_font_encoding_drops_its_run_and_declares_it() {
    let a = extract_ok(engine_fx("broken-font-encoding"));
    let texts: Vec<&str> = runs(&a).iter().map(|r| r.text.as_str()).collect();

    // The decodable run survives, exactly.
    assert_eq!(
        texts,
        vec!["Readable"],
        "text the font CAN map must be extracted normally; only the unmappable run is lost"
    );

    // And the mojibake a naive reader would emit is absent. Codes 200/201/202 are
    // E-grave/E-acute/E-circumflex in WinAnsiEncoding, which is what a reader that ignored
    // `/Differences` — or fell back to the base encoding on a glyph-name miss — would produce.
    let all_text = texts.join("");
    for ch in ['\u{c8}', '\u{c9}', '\u{ca}', '\u{fffd}'] {
        assert!(
            !all_text.contains(ch),
            "the artifact contains U+{:04X}, which the document does not say. A substituted \
             character in an evidence artifact is indistinguishable downstream from one the \
             document really carried.",
            ch as u32
        );
    }

    // The loss is declared, with a count.
    let lim = a
        .assurance
        .limitations
        .iter()
        .find(|l| {
            l.code == ethos_parser_pdf::limitations::BROKEN_FONT_ENCODING
                && l.scope == ethos_parser_core::LimitationScope::Document
        })
        .expect("a dropped run must be declared, not silently absent");
    assert!(
        lim.detail.contains("1 text run"),
        "the declaration must say how much is missing: {}",
        lim.detail
    );

    // The page was read, so its state is `processed` and the terminal state is `complete`.
    // Deliberate, and worth recording: `partial` in this contract means pages were never
    // attempted, not that some text on a read page was undecodable. The limitation is what
    // carries "the text here is incomplete", and it says so in as many words.
    assert_eq!(
        a.assurance.terminal_state,
        ethos_parser_core::ProcessingTerminalState::Complete
    );
    assert!(
        lim.detail.contains("must not infer"),
        "the declaration must warn against reading absence as blankness: {}",
        lim.detail
    );
}

/// **A page that lost runs says which page it is, how many it lost and how many it kept.**
///
/// The document total names no page, so a page that kept 6 of its 7 runs read as whole. Page 2 of
/// this fixture draws the same seven runs as page 1 through a font that maps all but one; page 1
/// must get no entry, and a query bound to page 2 is no longer a real observation.
#[test]
fn a_page_that_lost_runs_names_itself_and_both_counts() {
    use ethos_parser_core::{LimitationScope, PageBindingResult};
    let a = extract_ok(engine_fx("shared-content-stream"));
    let code = ethos_parser_pdf::limitations::BROKEN_FONT_ENCODING;
    let (pages, document): (Vec<_>, Vec<_>) = a
        .assurance
        .limitations
        .iter()
        .filter(|l| l.code == code)
        .partition(|l| l.scope != LimitationScope::Document);
    assert_eq!(pages.len(), 1, "only the page that lost a run: {pages:?}");
    assert_eq!(pages[0].scope, LimitationScope::Page(2));
    assert!(
        pages[0].detail.starts_with("1 text run(s) lost, 6 kept:"),
        "{}",
        pages[0].detail
    );
    // The counts are fields, so no consumer reads a number out of prose; and the document's entry
    // carries none, being the sum of the pages'.
    assert_eq!((pages[0].lost, pages[0].kept), (Some(1), Some(6)));
    assert_eq!((document[0].lost, document[0].kept), (None, None));
    assert_eq!(a.assurance.page_binding_status(1), PageBindingResult::Ok);
    assert_eq!(
        a.assurance.page_binding_status(2),
        PageBindingResult::CapabilityLimited {
            limitation_code: code.to_string()
        }
    );
}

/// A clean document declares no encoding limitation.
///
/// Guards the guard: a limitation attached unconditionally would make the test above pass on any
/// document at all.
#[test]
fn a_document_that_decodes_cleanly_claims_no_encoding_problem() {
    let a = extract_ok(engine_fx("measured-ink-box"));
    assert!(
        !a.assurance
            .limitations
            .iter()
            .any(|l| l.code == ethos_parser_pdf::limitations::BROKEN_FONT_ENCODING),
        "a document with no encoding holes must not claim one"
    );
}

/// **A document whose text layer decodes to nothing is refused outright.**
///
/// The line between "declare" and "refuse". An artifact carrying zero runs would be
/// indistinguishable from a genuinely blank page, and that is a difference a caller must be able
/// to see — so this one is `docs/01-CONTRACT.md` §8 territory rather than a limitation.
#[test]
fn a_document_that_decodes_nothing_is_refused_rather_than_emptied() {
    // Built here rather than by editing the fixture: removing a run from a PDF's content stream
    // moves every byte after it, so the xref offsets and `/Length` both go stale and the
    // document fails to *open* — which would have tested the trailer parser, not the encoding.
    let doc = pdf_with_only_unmappable_text();

    let profile = Profile::default();
    let d = Document::open_bytes(&doc, &profile).expect("still a structurally valid PDF");
    let e = ethos_parser_pdf::extract(&d, &profile)
        .expect_err("a document with no decodable text has no usable text layer");

    assert_eq!(e.code(), "unsupported", "got {e}");
    assert!(
        e.to_string().contains("text layer is unusable"),
        "the refusal must name what went wrong: {e}"
    );
}

/// One page, one font whose `/Differences` resolve to nothing, one run of unmappable codes.
///
/// The same shape `fixtures/engine/broken-font-encoding` carries, minus the readable run. Offsets
/// are computed, so the document is genuinely well-formed and the only thing wrong with it is the
/// encoding.
fn pdf_with_only_unmappable_text() -> Vec<u8> {
    pdf_of_pages(&[UNMAPPABLE])
}

/// A show no font here maps: three codes `/Differences` names after glyphs that do not exist.
const UNMAPPABLE: &str = "BT /F1 24 Tf 1 0 0 1 72 40 Tm (\\310\\311\\312) Tj ET";

/// One page per content stream, all drawn through the font [`UNMAPPABLE`] needs.
fn pdf_of_pages(contents: &[&str]) -> Vec<u8> {
    let widths = vec!["500"; 95].join(" ");
    let kids: Vec<String> = (0..contents.len())
        .map(|i| format!("{} 0 R", 4 + 2 * i))
        .collect();
    let mut objects: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        format!(
            "<< /Type /Pages /Kids [{}] /Count {} >>",
            kids.join(" "),
            kids.len()
        )
        .into_bytes(),
        format!(
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding << /Type /Encoding \
             /BaseEncoding /WinAnsiEncoding /Differences [200 /nonexistentglyphone \
             /nonexistentglyphtwo /nonexistentglyphthree] >> /FirstChar 32 /LastChar 126 \
             /Widths [{widths}] >>"
        )
        .into_bytes(),
    ];
    for (i, content) in contents.iter().enumerate() {
        objects.push(
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 144] \
                 /Resources << /Font << /F1 3 0 R >> >> /Contents {} 0 R >>",
                5 + 2 * i
            )
            .into_bytes(),
        );
        objects.push(
            format!(
                "<< /Length {} >>\nstream\n{content}\nendstream",
                content.len()
            )
            .into_bytes(),
        );
    }
    pdf_from_objects(&objects)
}

/// **A page that kept no run of its text is not `processed`, and the rest of the document is.**
///
/// Page 2 draws text and none of it could be mapped, so its empty run list says nothing about the
/// page; `unsupported` says so in its state, and the run is partial. Page 1 lost a run and kept
/// one: its counts say so and no threshold does, so it stays processed. Page 3 is blank, which is
/// the page an emptied one must not be confused with.
#[test]
fn a_page_that_kept_no_run_is_unsupported() {
    use ethos_parser_core::{PageState, ProcessingTerminalState};
    let some = format!("BT /F1 24 Tf 1 0 0 1 72 110 Tm (Readable) Tj ET {UNMAPPABLE}");
    let a = extract_bytes(&pdf_of_pages(&[&some, UNMAPPABLE, ""])).expect("two pages read");
    let code = ethos_parser_pdf::limitations::BROKEN_FONT_ENCODING;
    let states: Vec<&PageState> = a.assurance.page_states.iter().map(|e| &e.state).collect();
    assert_eq!(
        states,
        [
            &PageState::Processed,
            &PageState::Unsupported(code.into()),
            &PageState::Processed
        ]
    );
    assert!(
        matches!(a.assurance.terminal_state, ProcessingTerminalState::Partial(g)
            if g.pages_not_processed == 1 && g.first_gap_page == 2),
        "{:?}",
        a.assurance.terminal_state
    );
    assert!(a.assurance.every_gap_names_a_declared_limitation());
    // The page keeps its record: only its state says its text is missing.
    assert_eq!(a.pages.len(), 3);
    let losses: Vec<(u32, u32, Option<u32>)> = a
        .assurance
        .source_losses()
        .iter()
        .map(|l| (l.page, l.lost, l.kept))
        .collect();
    assert_eq!(losses, [(1, 1, Some(1)), (2, 1, Some(0))]);
}

/// **A page this reader cannot read fails alone, and the pages that read are kept** (decision
/// #197). Page 2 ends inside a string, which its tokeniser cannot read, and page 3 shows text
/// before any `Tf`, which is malformed; each refused the whole document, and pages 1 and 4 with
/// it. Each is now `unsupported` or `failed` as its error was, under `page-not-read`, which holds
/// the error and reaches every projection as a lost page. A document none of whose pages read is
/// still refused, with its first page's error.
#[test]
fn a_page_that_cannot_be_read_fails_alone() {
    use ethos_parser_core::{EngineError, PageState, ProcessingTerminalState};
    let read = "BT /F1 24 Tf 1 0 0 1 72 110 Tm (Readable) Tj ET";
    let unended = "BT /F1 24 Tf 1 0 0 1 72 110 Tm (Unended Tj ET";
    let fontless = "BT 1 0 0 1 72 110 Tm (Fontless) Tj ET";
    let a =
        extract_bytes(&pdf_of_pages(&[read, unended, fontless, read])).expect("pages 1 and 4 read");
    let code = ethos_parser_core::codes::PAGE_NOT_READ;
    let states: Vec<&PageState> = a.assurance.page_states.iter().map(|e| &e.state).collect();
    assert_eq!(
        states,
        [
            &PageState::Processed,
            &PageState::Unsupported(code.into()),
            &PageState::Failed(code.into()),
            &PageState::Processed
        ]
    );
    assert!(
        matches!(a.assurance.terminal_state, ProcessingTerminalState::Partial(g)
            if g.pages_not_processed == 2 && g.first_gap_page == 2),
        "{:?}",
        a.assurance.terminal_state
    );
    assert!(a.assurance.every_gap_names_a_declared_limitation());
    assert_eq!(
        runs(&a).iter().map(|r| r.text.as_str()).collect::<Vec<_>>(),
        ["Readable", "Readable"]
    );
    let losses: Vec<(String, u32, u32, Option<u32>)> = a
        .assurance
        .source_losses()
        .into_iter()
        .map(|l| (l.code, l.page, l.lost, l.kept))
        .collect();
    assert_eq!(
        losses,
        [(code.into(), 2, 1, None), (code.into(), 3, 1, None)]
    );
    let detail = |page: u32| {
        a.assurance
            .limitations
            .iter()
            .find(|l| l.code == code && l.scope == ethos_parser_core::LimitationScope::Page(page))
            .map(|l| l.detail.clone())
            .unwrap_or_default()
    };
    assert!(
        detail(2).contains("content stream tokeniser: page 2"),
        "{}",
        detail(2)
    );
    assert!(detail(3).contains("before any Tf"), "{}", detail(3));
    let e = extract_bytes(&pdf_of_pages(&[unended, fontless])).expect_err("no page reads");
    assert!(
        matches!(&e, EngineError::Unsupported { what, detail }
            if what == "content stream tokeniser" && detail.starts_with("page 1:")),
        "{e:?}"
    );
}

/// **A figure region and an image name the runs drawn inside them, and the runs stay text**
/// (decision #97): `Over`, set on a placed image, is in the image's `runs_inside`; `Bar`, set
/// inside a chart drawn as three touching bars, in the figure region's; `Below`, under both, in
/// neither; `Tilted`, under an image placed at 45°, which has no rectangle, in none — and every
/// one is still a run in the text.
#[test]
fn a_figure_and_an_image_name_the_runs_drawn_inside_them() {
    let content = b"q 100 0 0 100 30 150 cm /Im1 Do Q\n\
        q 35 35 -35 35 230 30 cm /Im1 Do Q\n\
        180 150 30 100 re f 210 150 30 80 re f 240 150 30 60 re f\n\
        BT /F1 10 Tf 1 0 0 1 40 200 Tm (Over) Tj ET\n\
        BT /F1 10 Tf 1 0 0 1 185 160 Tm (Bar) Tj ET\n\
        BT /F1 10 Tf 1 0 0 1 40 40 Tm (Below) Tj ET\n\
        BT /F1 10 Tf 1 0 0 1 225 60 Tm (Tilted) Tj ET";
    let stream = |dict: &str, data: &[u8]| -> Vec<u8> {
        let mut out = format!("<< {dict} /Length {} >>\nstream\n", data.len()).into_bytes();
        out.extend_from_slice(data);
        out.extend_from_slice(b"\nendstream");
        out
    };
    let objects: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Resources << /Font << /F1 5 0 R \
           >> /XObject << /Im1 6 0 R >> >> /Contents 4 0 R >>"
            .to_vec(),
        stream("", content),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
        stream(
            "/Type /XObject /Subtype /Image /Width 1 /Height 1 /ColorSpace /DeviceGray \
             /BitsPerComponent 8",
            &[0x80],
        ),
    ];
    let a = extract_bytes(&pdf_from_objects(&objects)).expect("extracts");
    let rep = ethos_parser_pdf::to_representation(&a, &Profile::default()).expect("projects");
    let payload = rep.payload();
    let id = |text: &str| -> ethos_parser_core::NodeId {
        payload
            .nodes
            .iter()
            .find(|n| n.text == text)
            .unwrap_or_else(|| panic!("`{text}` is still a run"))
            .id
            .clone()
    };
    assert_eq!(payload.figures.len(), 1, "the three bars");
    assert_eq!(payload.figures[0].runs_inside, [id("Bar")]);
    let images: Vec<_> = payload
        .nodes
        .iter()
        .filter_map(|n| match (&n.attributes, &n.native_locator) {
            (
                ethos_parser_core::NodeAttributes::Image(image),
                ethos_parser_core::NativeLocator::PdfImage(at),
            ) => Some((&at.rect, image)),
            _ => None,
        })
        .collect();
    assert_eq!(images.len(), 2, "the placed image and the tilted one");
    for (rect, image) in images {
        match rect {
            ethos_parser_core::PaintedRect::Painted(_) => {
                assert_eq!(image.runs_inside, [id("Over")]);
            }
            other => assert!(
                image.runs_inside.is_empty(),
                "a placement with no rectangle ({other:?}) holds no run: {:?}",
                image.runs_inside
            ),
        }
    }
    let _ = (id("Below"), id("Tilted"));
}

/// **A band of abutting fills of one colour is one cell** (`ruled-rects-v13`, decision #100): a
/// timetable's title drawn as two grey fills, `Weekdays` on one and `to The Bronx` on the other,
/// over four stations. Filled and stroked, the fills draw their edges; a form's copy of one is
/// dropped with the form's ink.
#[test]
fn a_band_of_abutting_fills_of_one_colour_is_one_cell() {
    let band = |paint: &str, form: bool| -> Vec<(u32, String)> {
        let content = format!(
            "0.5 g 20 200 200 40 re {paint} 220 200 200 40 re {paint}\n\
             0 g 20 160 100 40 re S 120 160 100 40 re S 220 160 100 40 re S 320 160 100 40 re S\n\
             {}\
             BT /F1 10 Tf 1 0 0 1 30 215 Tm (Weekdays) Tj ET\n\
             BT /F1 10 Tf 1 0 0 1 340 215 Tm (to The Bronx) Tj ET\n\
             BT /F1 8 Tf 1 0 0 1 25 175 Tm (Fordham) Tj ET\n\
             BT /F1 8 Tf 1 0 0 1 125 175 Tm (Tremont) Tj ET\n\
             BT /F1 8 Tf 1 0 0 1 225 175 Tm (Burnside) Tj ET\n\
             BT /F1 8 Tf 1 0 0 1 325 175 Tm (Kingsbridge) Tj ET",
            if form { "/Fm1 Do\n" } else { "" }
        );
        let stream = |dict: &str, data: &[u8]| -> Vec<u8> {
            let mut out = format!("<< {dict} /Length {} >>\nstream\n", data.len()).into_bytes();
            out.extend_from_slice(data);
            out.extend_from_slice(b"\nendstream");
            out
        };
        let objects: Vec<Vec<u8>> = vec![
            b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 450 300] /Resources << /Font << /F1 5 0 R \
               >> /XObject << /Fm1 6 0 R >> >> /Contents 4 0 R >>"
                .to_vec(),
            stream("", content.as_bytes()),
            b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
            stream(
                "/Type /XObject /Subtype /Form /BBox [0 0 450 300]",
                b"0.5 g 20 200 200 40 re f",
            ),
        ];
        let a = extract_bytes(&pdf_from_objects(&objects)).expect("extracts");
        assert_eq!(a.pages[0].tables.len(), 1, "{paint}, form {form}");
        let t = &a.pages[0].tables[0];
        t.cells
            .iter()
            .filter(|c| c.position.row == 0)
            .map(|c| (c.position.colspan, c.text.clone()))
            .collect()
    };
    let one = vec![(4, "Weekdaysto The Bronx".to_string())];
    assert_eq!(band("f", false), one);
    assert_eq!(band("f", true), one);
    assert_eq!(
        band("B", false),
        [(2, "Weekdays".to_string()), (2, "to The Bronx".to_string())]
    );
}

/// One page 450 by 300 points drawing `content`, with Helvetica as `/F1`.
fn helvetica_wide_page(content: &str) -> ExtractArtifact {
    let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 450 300] \
                /Resources << /Font << /F1 5 0 R >> >> /Contents 4 0 R >>";
    let stream = format!(
        "<< /Length {} >>\nstream\n{content}\nendstream",
        content.len()
    );
    let objects: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        page.as_bytes().to_vec(),
        stream.into_bytes(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
    ];
    extract_bytes(&pdf_from_objects(&objects)).expect("extracts")
}

/// Each row of the text in the cells of a page's `i`th table, joined with `|`.
fn grid_of(page: &ethos_parser_pdf::PageExtract, i: usize) -> Vec<String> {
    let t = &page.tables[i];
    (0..t.rows)
        .map(|r| {
            (0..t.columns)
                .map(|c| {
                    t.cells
                        .iter()
                        .find(|x| x.position.row == r && x.position.column == c)
                        .map_or("", |x| x.text.as_str())
                })
                .collect::<Vec<_>>()
                .join("|")
        })
        .collect()
}

/// **A table striped in alternate rows is read whole, never as its painted rows**
/// (`ruled-rects-v14`, decision #113): five rows, the second and the fourth filled cell by cell.
/// The ruled rule's grid of the painted rows holds no text of the rows between, so it is refused,
/// and says why; the rule reading the text's alignment reads all five rows.
#[test]
fn a_table_striped_in_alternate_rows_is_read_whole() {
    let rows = [
        ["Item", "Count", "Share"],
        ["Alder", "12", "4.1"],
        ["Birch", "30", "9.8"],
        ["Cedar", "7", "2.2"],
        ["Elm", "19", "6.0"],
    ];
    let mut content = String::new();
    for r in [1, 3] {
        let y = 244 - 20 * r;
        content += &format!("0.85 g 30 {y} 120 20 re 150 {y} 120 20 re 270 {y} 120 20 re f\n");
    }
    content += "0 g\n";
    for (r, row) in rows.iter().enumerate() {
        for (x, s) in [40, 160, 280].into_iter().zip(row) {
            let y = 250 - 20 * r;
            content += &format!("BT /F1 10 Tf 1 0 0 1 {x} {y} Tm ({s}) Tj ET\n");
        }
    }
    let a = helvetica_wide_page(&content);
    let tables = &a.pages[0].tables;
    assert!(
        tables
            .iter()
            .all(|t| t.rule != ethos_parser_core::TABLE_DETECTION_V14),
        "{tables:?}"
    );
    assert_eq!(tables.len(), 1, "{tables:?}");
    assert_eq!(
        grid_of(&a.pages[0], 0),
        [
            "Item|Count|Share",
            "Alder|12|4.1",
            "Birch|30|9.8",
            "Cedar|7|2.2",
            "Elm|19|6.0"
        ]
    );
    let refused = a
        .assurance
        .limitations
        .iter()
        .find(|l| l.code == ethos_parser_core::codes::RULED_TABLE_CANDIDATE_REFUSED)
        .expect("the ruled rule says why");
    assert!(
        refused
            .detail
            .contains("text set inside a grid in rows it did not draw: "),
        "{}",
        refused.detail
    );
}

/// **A table ruled in rules a fill outlines is a ruled table** (`ruled-rects-v14`, decision
/// #113): its frame one path of ten points, an outer rectangle and an inner one three quarters of
/// a point in, and each rule inside it a filled outline bevelled at both ends, as some producers
/// draw a table's borders. The ruled rule reads its three rows and two columns where the frame
/// stands.
#[test]
fn a_table_ruled_in_outlined_rules_is_a_ruled_table() {
    let mut content = String::from(
        "0 g 30 140 m 30 260 l 330 260 l 330 140 l 30 140 l \
         30.75 140.75 l 329.25 140.75 l 329.25 259.25 l 30.75 259.25 l 30.75 140.75 l h f\n",
    );
    for y in [220.0, 180.0] {
        content += &format!(
            "30 {y} m 330 {y} l 329.25 {} l 30.75 {} l h f\n",
            y - 0.75,
            y - 0.75
        );
    }
    content += "150 260 m 150 140 l 149.25 140.75 l 149.25 259.25 l h f\n";
    for (r, row) in [["Region", "Total"], ["North", "41"], ["South", "57"]]
        .iter()
        .enumerate()
    {
        for (x, s) in [40, 160].into_iter().zip(row) {
            let y = 235 - 40 * r;
            content += &format!("BT /F1 10 Tf 1 0 0 1 {x} {y} Tm ({s}) Tj ET\n");
        }
    }
    let a = helvetica_wide_page(&content);
    let tables = &a.pages[0].tables;
    assert_eq!(tables.len(), 1, "{tables:?}");
    let t = &tables[0];
    assert_eq!(t.rule, ethos_parser_core::TABLE_DETECTION_V14);
    assert_eq!(
        (t.rect.x0, t.rect.y0),
        (3000, 4000),
        "where the frame stands"
    );
    assert_eq!(
        grid_of(&a.pages[0], 0),
        ["Region|Total", "North|41", "South|57"]
    );
}

// -------------------------------------------------------------------------------------------
// What a page may cost (review 2026-09-25)
// -------------------------------------------------------------------------------------------

/// A PDF whose pages each draw one deflated content stream, with Helvetica as `/F1`.
fn pdf_of_deflated_pages(contents: &[Vec<u8>]) -> Vec<u8> {
    use std::io::Write;
    let mut objects: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        Vec::new(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
    ];
    let mut kids = Vec::new();
    for content in contents {
        let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
        z.write_all(content).expect("deflates");
        let data = z.finish().expect("deflates");
        let page = objects.len() + 1;
        kids.push(format!("{page} 0 R"));
        objects.push(
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] \
                 /Resources << /Font << /F1 3 0 R >> >> /Contents {} 0 R >>",
                page + 1
            )
            .into_bytes(),
        );
        let mut stream = format!(
            "<< /Length {} /Filter /FlateDecode >>\nstream\n",
            data.len()
        )
        .into_bytes();
        stream.extend_from_slice(&data);
        stream.extend_from_slice(b"\nendstream");
        objects.push(stream);
    }
    objects[1] = format!(
        "<< /Type /Pages /Kids [{}] /Count {} >>",
        kids.join(" "),
        contents.len()
    )
    .into_bytes();
    pdf_from_objects(&objects)
}

/// One run of `text` in five operations, then `extra` more that draw nothing.
fn content_of(text: &str, extra: usize) -> Vec<u8> {
    let mut content = format!("BT /F1 12 Tf 72 720 Td ({text}) Tj ET\n").into_bytes();
    for _ in 0..extra {
        content.extend_from_slice(b"0 w\n");
    }
    content
}

fn extract_bytes(bytes: &[u8]) -> Result<ExtractArtifact, ethos_parser_core::EngineError> {
    let profile = Profile::default();
    let doc = Document::open_bytes(bytes, &profile).expect("opens");
    ethos_parser_pdf::extract(&doc, &profile)
}

fn resource_limit(e: ethos_parser_core::EngineError) -> (String, String) {
    match e {
        ethos_parser_core::EngineError::ResourceLimit { limit, configured } => (limit, configured),
        other => panic!("expected a resource limit, got {other}"),
    }
}

/// **A page denser than the parallel read admits is read alone afterwards, and nothing of it is
/// lost** (review 2026-09-25).
///
/// Pages past 65,536 operations leave the parallel read, so dense pages cost one at a time whatever
/// the core count. The failure this catches: a deferred page never read again, read as empty, or
/// put out of page order.
#[test]
fn a_dense_page_is_read_alone_after_the_others_and_nothing_is_lost() {
    let bytes = pdf_of_deflated_pages(&[content_of("Dense", 70_000), content_of("Light", 0)]);
    let artifact = extract_bytes(&bytes).expect("a dense page within the ceiling reads");
    let texts: Vec<&str> = runs(&artifact).iter().map(|r| r.text.as_str()).collect();
    assert_eq!(texts, ["Dense", "Light"]);
}

/// **A page past 1,048,576 operations is refused, naming the page.**
///
/// 17 KB of `0 w` reached 2.6 GB on one page. The failure this catches: no ceiling, a ceiling
/// that moved, or a refusal that does not say which page.
#[test]
fn a_page_past_the_operation_ceiling_is_refused_by_name() {
    let bytes = pdf_of_deflated_pages(&[content_of("x", (1 << 20) - 5 + 1)]);
    let e = extract_bytes(&bytes).expect_err("one operation past the ceiling");
    assert_eq!(resource_limit(e), page_ceiling());
}

/// The page ceiling's refusal on page 1.
fn page_ceiling() -> (String, String) {
    (
        "content operations on page 1, or operand tokens / 8, or shown text bytes / 16".to_string(),
        "1048576".to_string(),
    )
}

/// **A page past 8,388,608 operand tokens is refused, naming the page, before `lopdf` builds
/// them** (decision #210). 54 KB of empty arrays took 5.8 GB, and 52 KB of `TJ` strings 1.7 GB,
/// well within 1,048,576 operations: each empty array costs `lopdf` about 750 bytes. A page costs
/// an operation for every eight tokens, and this one is one token past. The failure this catches:
/// operands uncounted, or the refusal not naming the page.
#[test]
fn a_page_past_the_operand_ceiling_is_refused_by_name() {
    // Eight tokens of operands, `(x)` counting four, and the array's two brackets beside its
    // numbers: 8,388,609, one past.
    let numbers = (1 << 23) - 10 + 1;
    let mut content = b"BT /F1 12 Tf 72 720 Td (x) Tj [".to_vec();
    content.extend(b"0 ".repeat(numbers));
    content.extend(b"] TJ ET\n");
    let e = extract_bytes(&pdf_of_deflated_pages(&[content])).expect_err("one token past");
    assert_eq!(resource_limit(e), page_ceiling());
}

/// **A page whose content decodes past 64 MiB is refused, naming the page.**
///
/// The failure this catches: an unbounded decode of a page's content, which deflate lets a few
/// kilobytes of source ask for.
#[test]
fn a_page_whose_content_decodes_past_the_ceiling_is_refused_by_name() {
    let bytes = pdf_of_deflated_pages(&[vec![b' '; 64 * 1024 * 1024 + 1]]);
    let e = extract_bytes(&bytes).expect_err("one byte past the ceiling");
    assert_eq!(
        resource_limit(e),
        (
            "decoded bytes of page 1's content streams".to_string(),
            "67108864".to_string()
        )
    );
}

/// **A page whose content decodes past 64 MiB through a filter other than Flate is refused too.**
///
/// A Flate stream is measured by the inflate that checks it reaches its end; every other filter
/// only by the decode. ASCII85's `z` is four zero bytes, so 16 MiB of it decodes past the ceiling.
/// The failure this catches: a bound on the Flate check alone.
#[test]
fn a_page_whose_ascii85_content_decodes_past_the_ceiling_is_refused_by_name() {
    let mut data = vec![b'z'; 16 * 1024 * 1024 + 1];
    data.extend_from_slice(b"~>");
    let mut stream = format!(
        "<< /Length {} /Filter /ASCII85Decode >>\nstream\n",
        data.len()
    )
    .into_bytes();
    stream.extend_from_slice(&data);
    stream.extend_from_slice(b"\nendstream");
    let bytes = pdf_from_objects(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R >>".to_vec(),
        stream,
    ]);
    let e = extract_bytes(&bytes).expect_err("four bytes past the ceiling");
    assert_eq!(
        resource_limit(e),
        (
            "decoded bytes of page 1's content streams".to_string(),
            "67108864".to_string()
        )
    );
}

/// **An inline image inflating past 64 MiB is refused for its size, not read as though it ended**
/// (review 2026-09-25).
///
/// Whether a filtered inline image's data ends at its `EI` window is checked by inflating it, and
/// past the ceiling that check stops. The failure this catches: an unbounded inflate of a few
/// kilobytes of source, or a window accepted because its end was never shown.
#[test]
fn an_inline_image_inflating_past_the_ceiling_is_refused_for_its_size() {
    use std::io::Write;
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
    z.write_all(&vec![0u8; 64 * 1024 * 1024 + 1])
        .expect("deflates");
    let mut content =
        b"BT /F1 12 Tf 72 720 Td (x) Tj ET\nBI /W 1 /H 1 /CS /G /BPC 8 /F /Fl ID ".to_vec();
    content.extend_from_slice(&z.finish().expect("deflates"));
    content.extend_from_slice(b"\nEI\n");
    let e = extract_bytes(&pdf_of_deflated_pages(&[content])).expect_err("past the ceiling");
    assert!(
        e.to_string().contains("inflating past 67108864 bytes"),
        "refused for its size: {e}"
    );
}

/// **An object stream decoding past 64 MiB is refused at open, naming it** (review
/// 2026-09-25).
///
/// `lopdf` decodes object streams while it loads, before any check here runs. With its limit it
/// drops such a stream rather than refusing it, and the open refuses every object the stream held.
/// The failure this catches: an unbounded decode at load, or a drop read as an absence.
#[test]
fn an_object_stream_decoding_past_the_ceiling_is_refused_at_open() {
    use std::io::Write;
    let mut out = b"%PDF-1.7\n".to_vec();
    let mut offsets = [0usize; 7];
    let mut object = |out: &mut Vec<u8>, n: usize, body: &[u8]| {
        offsets[n] = out.len();
        out.extend_from_slice(format!("{n} 0 obj\n").as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    };
    object(&mut out, 1, b"<< /Type /Catalog /Pages 2 0 R >>");
    object(&mut out, 2, b"<< /Type /Pages /Kids [5 0 R] /Count 1 >>");
    object(
        &mut out,
        5,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] >>",
    );
    // Object 4 lives in object stream 3, behind 64 MiB of padding.
    let header = b"4 0 ";
    let mut decoded = header.to_vec();
    decoded.extend_from_slice(b"<< /Filler true >>");
    decoded.resize(64 * 1024 * 1024 + 1, b' ');
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
    z.write_all(&decoded).expect("deflates");
    let data = z.finish().expect("deflates");
    let mut stream = format!(
        "<< /Type /ObjStm /N 1 /First {} /Filter /FlateDecode /Length {} >>\nstream\n",
        header.len(),
        data.len()
    )
    .into_bytes();
    stream.extend_from_slice(&data);
    stream.extend_from_slice(b"\nendstream");
    object(&mut out, 3, &stream);
    // As large as a file whose streams may unpack to so much (decision #209).
    out.push(b'%');
    out.resize(out.len() + (64 << 20) / 32, b'x');
    out.push(b'\n');
    // The cross-reference stream: W [1 4 2], object 4 compressed in stream 3 at index 0.
    let xref_at = out.len();
    let mut entries = Vec::new();
    for (n, &offset) in offsets.iter().enumerate() {
        let (kind, field2, field3): (u8, u32, u16) = match n {
            0 => (0, 0, 65535),
            4 => (2, 3, 0),
            6 => (1, u32::try_from(xref_at).expect("small"), 0),
            _ => (1, u32::try_from(offset).expect("small"), 0),
        };
        entries.push(kind);
        entries.extend_from_slice(&field2.to_be_bytes());
        entries.extend_from_slice(&field3.to_be_bytes());
    }
    out.extend_from_slice(
        format!(
            "6 0 obj\n<< /Type /XRef /Size 7 /W [1 4 2] /Root 1 0 R /Length {} >>\nstream\n",
            entries.len()
        )
        .as_bytes(),
    );
    out.extend_from_slice(&entries);
    out.extend_from_slice(format!("\nendstream\nendobj\nstartxref\n{xref_at}\n%%EOF\n").as_bytes());

    let e = Document::open_bytes(&out, &Profile::default()).expect_err("refused at open");
    assert!(
        e.to_string().contains("object 3 0 R is an object stream")
            && e.to_string()
                .contains("decodes to more than 67108864 bytes"),
        "{e}"
    );
}

/// **A cross-reference stream that decodes past the ceiling is refused for its size** (decision
/// #208), and not as one that is malformed, wherever in the chain it stands.
#[test]
fn a_cross_reference_stream_that_decodes_past_the_ceiling_is_refused_for_its_size() {
    use std::io::Write;
    let mut bytes = pdf_from_objects(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] >>".to_vec(),
    ]);
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
    z.write_all(&vec![0; 64 * 1024 * 1024 + 1])
        .expect("deflates");
    let data = z.finish().expect("deflates");
    // As large as a file that may decode so much (decision #209).
    bytes.push(b'%');
    bytes.resize(bytes.len() + (64 << 20) / 32, b'x');
    bytes.push(b'\n');
    let stream = bytes.len();
    bytes.extend_from_slice(
        format!(
            "4 0 obj\n<< /Type /XRef /Size 5 /W [1 4 2] /Index [4 1] /Filter /FlateDecode /Length {} \
             >>\nstream\n",
            data.len()
        )
        .as_bytes(),
    );
    bytes.extend_from_slice(&data);
    bytes.extend_from_slice(b"\nendstream\nendobj\n");
    let newest = with_revision(bytes, "", &format!("/XRefStm {stream} "));
    for bytes in [&newest, &with_revision(newest.clone(), "", "")] {
        let e = Document::open_bytes(bytes, &Profile::default()).expect_err("past the ceiling");
        assert_eq!(
            resource_limit(e),
            (
                "decoded bytes of a cross-reference or object stream".to_string(),
                "67108864".to_string()
            )
        );
    }
}

/// A well-formed PDF from its objects, numbered from 1 in order, with computed xref offsets.
fn pdf_from_objects(objects: &[Vec<u8>]) -> Vec<u8> {
    let mut out = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::new();
    for (i, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref_at = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n", objects.len() + 1).as_bytes());
    out.extend_from_slice(b"0000000000 65535 f \n");
    for off in &offsets {
        // Exactly 20 bytes, per PDF 32000-1 §7.5.4 — this document is not exercising the repair.
        out.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n",
            objects.len() + 1
        )
        .as_bytes(),
    );
    out
}

// -------------------------------------------------------------------------------------------
// v1-S1 — ruled tables (docs/history/09-V1-MILESTONES.md S1)
// -------------------------------------------------------------------------------------------

/// **The ruled golden.** A 3×3 grid the document drew, with one merge and one empty cell.
#[test]
fn a_ruled_grid_is_reconstructed_with_spans_and_parent_ids() {
    let a = extract_ok(engine_fx("ruled-table-grid"));
    let page = &a.pages[0];
    assert_eq!(page.tables.len(), 1, "one drawn grid, one table");

    let t = &page.tables[0];
    assert_eq!((t.rows, t.columns), (3, 3));
    assert_eq!(t.cells.len(), 8, "9 slots, one cell covering two of them");

    // Zero-based, and span 1 means not merged.
    let cell = |row, col| {
        t.cells
            .iter()
            .find(|c| c.position.row == row && c.position.column == col)
            .unwrap_or_else(|| panic!("no cell at ({row}, {col})"))
    };
    assert_eq!(cell(0, 0).text, "Name");
    assert_eq!(cell(0, 1).text, "Q1");
    assert_eq!(cell(0, 2).text, "Q2");
    assert_eq!(cell(1, 0).text, "Alpha");
    assert_eq!(cell(1, 1).text, "10");

    // The merged cell owns both slots it covers.
    let merged = cell(2, 1);
    assert_eq!(merged.position.colspan, 2, "row 2 columns 1-2 are one cell");
    assert_eq!(merged.position.rowspan, 1);
    assert_eq!(merged.text, "n/a");
    assert_eq!(merged.position.slots().len(), 2);

    // Every cell names its parent, and no cell claims a span of zero.
    for c in &t.cells {
        assert_eq!(
            c.position.table_id, t.id,
            "a cell without its table is unaddressable"
        );
        assert!(c.position.is_well_formed(), "{:?}", c.position);
    }
}

/// **Fabrication 0.** A cell whose rectangle encloses no text is empty, not borrowed.
#[test]
fn a_cell_enclosing_no_text_is_empty_rather_than_filled_from_nearby() {
    let a = extract_ok(engine_fx("ruled-table-grid"));
    let t = &a.pages[0].tables[0];
    let empty = t
        .cells
        .iter()
        .find(|c| c.position.row == 1 && c.position.column == 2)
        .expect("row 1 column 2 exists");

    assert_eq!(
        empty.text, "",
        "the fixture puts no text in this cell; anything here came from a neighbour"
    );
    assert!(empty.run_indices.is_empty());
}

/// **Fabrication 0, as a property rather than an example.**
///
/// Every cell's text is the concatenation of the runs assigned to it, in order — so it is a
/// rearrangement of text the document contains and can never be a novel string.
#[test]
fn every_cell_text_is_built_only_from_extracted_runs() {
    // `ruled-table-overlap` left this list at v2-S20 for the reason given in
    // `no_table_cell_carries_text_the_document_did_not_put_there`: it now emits no table.
    for name in ["ruled-table-grid"] {
        let a = extract_ok(engine_fx(name));
        for page in &a.pages {
            let run_texts: Vec<&str> = page.runs.iter().map(|r| r.text.as_str()).collect();
            for t in &page.tables {
                for c in &t.cells {
                    let rebuilt: String = c.run_indices.iter().map(|i| run_texts[*i]).collect();
                    assert_eq!(
                        c.text, rebuilt,
                        "{name}: a cell's text must be exactly its assigned runs"
                    );
                    for i in &c.run_indices {
                        assert!(*i < run_texts.len(), "{name}: run index out of range");
                    }
                }
            }
        }
    }
}

/// **The cross-check agrees on the golden**, and the hostile fixture is REFUSED rather than
/// emitted with its disagreement noted beside it (v2-S20).
///
/// # What this asserted until v2-S20, and why it changed
///
/// It asserted that `ruled-table-overlap` produced a table carrying a `Mismatch` — the engine
/// saying, on the wire, *"two rectangles claim one face here and I have repaired nothing"*. That
/// was the right posture while it was the only one available, and v2-S20 measured what it was
/// worth: `ethos_parser_core::markdown` and `ethos_parser_core::html` project **every** table the artifact
/// carries and consult no check, so the grid reached a reader of either projection and the
/// disagreement reached nobody. On `nist-sp-800-218` that came to nine phantom grids of up to
/// 103 x 22 and 11 295 false-positive cell slots, every one of them already flagged by this check
/// and none of it acted on.
///
/// So the ruled rule now declines a grid whose **structural** half disagrees, and the fixture's
/// job changes with it: it still proves the engine sees the double claim and still proves nothing
/// is repaired to hide it, but the seeing is now a refusal on the artifact rather than a field
/// beside a grid. `tables::tests::the_cross_check_still_sees_two_rectangles_claiming_one_slot`
/// holds the check itself under test, and
/// `tables::tests::near_edges_fold_into_one_lattice_line` holds the case that still emits with a
/// `Mismatch`, so neither the check nor the wire state has been retired.
#[test]
fn the_locator_cross_check_agrees_on_the_golden_and_the_hostile_grid_is_refused() {
    let good = extract_ok(engine_fx("ruled-table-grid"));
    let t = &good.pages[0].tables[0];
    assert_eq!(
        t.check.outcome,
        ethos_parser_core::CheckStatus::Ok,
        "{:?}",
        t.check
    );
    assert_eq!(t.check.check_id, ethos_parser_core::LOCATOR_CHECK_V1);
    assert_eq!(t.rule, ethos_parser_core::TABLE_DETECTION_V14);

    // The hostile fixture draws overlapping rectangles. No table — and the artifact says why,
    // rather than saying nothing, which is the distinction `ruled-table-candidate-refused` exists
    // to keep.
    let bad = extract_ok(engine_fx("ruled-table-overlap"));
    let found: usize = bad.pages.iter().map(|p| p.tables.len()).sum();
    assert_eq!(
        found, 0,
        "a grid whose own cross-check rejects it structurally must not reach the artifact"
    );

    let refusal = bad
        .assurance
        .limitations
        .iter()
        .find(|l| l.code == ethos_parser_core::codes::RULED_TABLE_CANDIDATE_REFUSED)
        .expect("the refused candidate must be declared, not silently dropped");
    assert!(
        refusal.detail.contains("contradicts itself"),
        "the refusal must name the precondition that failed: {}",
        refusal.detail
    );
    assert!(
        refusal.detail.contains("structural"),
        "and carry what disagreed: {}",
        refusal.detail
    );
}

/// **Looked, found none.** A page whose text implies no grid produces an empty table list, not an
/// absent one and not a fabricated table around the page.
///
/// Narrowed at v1-S2. Through S1 this also covered `synthetic/table-regular-grid`, whose 3×2 grid
/// is laid out by text position with no path operators at all — S1 could only look for painted
/// rectangles, so it correctly found nothing there. S2 ships the alignment rule and that document
/// became the golden, so it moved to
/// `the_alignment_rule_finds_the_grid_the_ruled_rule_could_not`. What is left here is the case
/// that must stay empty under *both* rules: prose.
#[test]
fn a_page_that_implies_no_grid_reports_an_empty_table_list() {
    for path in [
        conformance("synthetic/simple-text/document.pdf"),
        conformance("synthetic/two-lines/document.pdf"),
    ] {
        let a = extract_ok(path.clone());
        for page in &a.pages {
            assert!(
                page.tables.is_empty(),
                "{path:?}: a page of prose has no table — and certainly not a 1x1 one around the \
                 page"
            );
        }
    }
}

/// **The S2 golden.** The document S1 measured as un-findable, found.
///
/// `synthetic/table-regular-grid` is six `Tm`/`Tj` pairs and **zero path operators**: its grid is
/// text position alone. v1-S1 reported `tables: []` on it and said so in a limitation. The whole
/// of v1-S2 is that this document now yields its table, with the same guarantees the ruled rule
/// gives — `CellSlot`-complete, cross-checked, and carrying only text the document contains.
#[test]
fn the_alignment_rule_finds_the_grid_the_ruled_rule_could_not() {
    let a = extract_ok(conformance("synthetic/table-regular-grid/document.pdf"));

    let tables: Vec<_> = a.pages.iter().flat_map(|p| p.tables.iter()).collect();
    assert_eq!(tables.len(), 1, "exactly one table, not one per row");
    let t = tables[0];

    assert_eq!((t.rows, t.columns), (3, 2));
    assert_eq!(t.cells.len(), 6, "every face is a cell");
    assert_eq!(
        t.rule,
        ethos_parser_core::TABLE_DETECTION_UNRULED_V1,
        "and it says which rule found it, rather than leaving that to be inferred"
    );

    // Zero-based, span 1 = not merged, every cell naming its parent.
    for c in &t.cells {
        assert_eq!((c.position.rowspan, c.position.colspan), (1, 1));
        assert!(!c.position.is_merged());
        assert_eq!(c.position.table_id, t.id, "a cell is addressable alone");
    }
    assert!(t
        .cells
        .iter()
        .any(|c| c.position.row == 0 && c.position.column == 0));

    // The text, cell by cell. This is the acceptance criterion in full: not "a 3x2 grid" but
    // "a 3x2 grid with the right words in the right cells".
    let at = |row: u32, column: u32| {
        t.cells
            .iter()
            .find(|c| c.position.row == row && c.position.column == column)
            .unwrap_or_else(|| panic!("no cell at ({row}, {column})"))
            .text
            .as_str()
    };
    assert_eq!(
        [at(0, 0), at(0, 1), at(1, 0), at(1, 1), at(2, 0), at(2, 1)],
        ["Name", "Score", "Alpha", "10", "Beta", "12"]
    );

    // Both derivations of this grid agree.
    assert_eq!(
        t.check.outcome,
        ethos_parser_core::CheckStatus::Ok,
        "{:?}",
        t.check
    );
}

/// **A header cell set over several columns heads them all** (decision #112), through the whole
/// extraction and into the HTML: `Retail` centred over the first pair of figures' names and
/// `Online` over the second, a line above the header row of a table read from the whitespace
/// across its rows, are a group row of two cells spanning two columns each, and the HTML writes
/// it and the header row under it as the table's header.
#[test]
fn a_header_cell_set_over_two_columns_spans_them_and_heads_the_html() {
    // Helvetica at 6 pt: 3 pt a glyph.
    let text = |x: f64, y: f64, s: &str| format!("BT /F1 6 Tf {x} {y} Td ({s}) Tj ET ");
    let mut stream = text(73.5, 268.0, "Retail") + &text(143.5, 268.0, "Online");
    for (x, s) in [
        (10.0, "Region"),
        (60.0, "Units"),
        (90.0, "Price"),
        (130.0, "Units"),
    ] {
        stream += &text(x, 260.0, s);
    }
    stream += &text(160.0, 260.0, "Price");
    // Each figure set flush right on its column, so no two of a column start together.
    let rows = [
        ["North", "7.5", "11.0", "8.1", "9.4"],
        ["South", "18.2", "9.1", "16.5", "17.7"],
        ["East", "4.0", "65.5", "5.2", "3.3"],
        ["West", "12.0", "70.2", "14.8", "12.9"],
    ];
    for (j, row) in rows.iter().enumerate() {
        let y = 250.0 - 10.0 * j as f64;
        stream += &text(10.0, y, row[0]);
        for (k, s) in row[1..].iter().enumerate() {
            let right = [75.0, 105.0, 145.0, 175.0][k];
            stream += &text(right - 3.0 * s.len() as f64, y, s);
        }
    }
    let a = helvetica_page(0, stream.as_bytes());
    let tables: Vec<_> = a.pages[0]
        .tables
        .iter()
        .filter(|t| t.rule == ethos_parser_core::TABLE_DETECTION_TRACKS_V16)
        .collect();
    assert_eq!(tables.len(), 1, "{:?}", a.pages[0].tables);
    let t = tables[0];
    assert_eq!((t.rows, t.columns), (6, 5));
    let head: Vec<(u32, u32, &str)> = t
        .cells
        .iter()
        .filter(|c| c.position.row == 0)
        .map(|c| (c.position.column, c.position.colspan, c.text.as_str()))
        .collect();
    assert_eq!(head, [(0, 1, ""), (1, 2, "Retail"), (3, 2, "Online")]);
    if let ethos_parser_core::CheckStatus::Mismatch { structural, .. } = &t.check.outcome {
        assert!(
            structural.is_empty(),
            "every slot covered once: {structural:?}"
        );
    }
    let profile = Profile::default();
    let rep = ethos_parser_pdf::to_representation(&a, &profile).expect("projects");
    let html = ethos_parser_core::to_html(
        &rep,
        &profile.parser_version,
        &profile.profile_sha256().unwrap(),
        &profile.html_rule,
    )
    .expect("projects")
    .html;
    let thead = html
        .split("<thead>")
        .nth(1)
        .and_then(|s| s.split("</thead>").next())
        .expect("a header");
    assert!(
        thead.contains("<th colspan=\"2\">Retail</th>")
            && thead.contains("<th colspan=\"2\">Online</th>")
            && thead.contains("<th>Region</th>")
            && thead.contains("<th>Units</th>"),
        "{html}"
    );
}

/// **Two tables drawn side by side are two tables** (decision #115), through the whole extraction:
/// two schedules written row by row across both are one table read from the whitespace across
/// their rows, and each drawn in a box of its own — stroked as a rectangle, or as a rule over it and
/// a rule under it — they are each read on their own.
#[test]
fn two_schedules_drawn_side_by_side_are_two_tables() {
    let text = |x: f64, y: f64, s: &str| format!("BT /F1 6 Tf {x} {y} Td ({s}) Tj ET ");
    // Each rate set flush right on its column, so no two of a column start together.
    let mut rows = String::new();
    for (k, (left, right, rate)) in [
        ("Age", "Age", "Rate"),
        ("65", "75", "95.70"),
        ("66", "76", "201.40"),
        ("67", "77", "1,208.15"),
        ("68", "78", "14.90"),
    ]
    .into_iter()
    .enumerate()
    {
        let (y, width) = (260.0 - 10.0 * k as f64, 3.0 * rate.len() as f64);
        rows += &(text(20.0, y, left) + &text(100.0 - width, y, rate));
        rows += &(text(230.0, y, right) + &text(310.0 - width, y, rate));
    }
    let tracks = |ink: &str| -> Vec<(u32, u32)> {
        helvetica_wide_page(&format!("{rows}{ink}")).pages[0]
            .tables
            .iter()
            .filter(|t| t.rule == ethos_parser_core::TABLE_DETECTION_TRACKS_V16)
            .map(|t| (t.rows, t.columns))
            .collect()
    };
    assert_eq!(tracks(""), [(5, 4)], "the premise: undrawn, one table");
    assert_eq!(
        tracks("0 G 15 215 95 53 re S 220 215 95 53 re S"),
        [(5, 2), (5, 2)],
        "a box round each"
    );
    // A rectangle painted white is the page, not ink: under both boxes, it divides nothing.
    let page = format!("1 g 10 212 315 50 re f 0 g {rows}0 G 15 215 95 53 re S 220 215 95 53 re S");
    let white: Vec<(u32, u32)> = helvetica_wide_page(&page).pages[0]
        .tables
        .iter()
        .filter(|t| t.rule == ethos_parser_core::TABLE_DETECTION_TRACKS_V16)
        .map(|t| (t.rows, t.columns))
        .collect();
    assert_eq!(white, [(5, 2), (5, 2)], "a white page under both boxes");
    assert_eq!(
        tracks("0 G 15 268 m 110 268 l S 15 215 m 110 215 l S 220 268 m 315 268 l S 220 215 m 315 215 l S"),
        [(5, 2), (5, 2)],
        "a rule over each and a rule under it"
    );
}

/// **A bar chart drawn as a form is no table of labels and values** (decision #173), through the
/// whole extraction: five labels written down the page, then their values, stand as two columns
/// where nothing is drawn between them, and not where a form paints a bar from the gutter at a row —
/// the ruled rule drops a form's ink, and the chart's bars are the evidence — at the first of four
/// rows or the last, or beside a column of prose, where the chart under its title is read inside
/// its own column. A form's bars painted white draw nothing a reader sees.
#[test]
fn a_bar_chart_drawn_as_a_form_is_no_table_of_labels_and_values() {
    let text =
        |size: u32, x: f64, y: f64, s: &str| format!("BT /F1 {size} Tf {x} {y} Td ({s}) Tj ET\n");
    let (labels, values) = (
        ["North", "South", "East", "West", "Central"],
        ["12.5", "30.1", "22.0", "8.4", "17.9"],
    );
    let y = |k: usize| 250.0 - 15.0 * k as f64;
    let tracks = |fill: &str, bars: &[usize], prose: bool, rows: usize| -> Vec<(u32, u32)> {
        // The labels', the bars' and the values' left edges.
        let (lx, bx, vx) = if prose {
            (300.0, 340.0, 400.0)
        } else {
            (20.0, 80.0, 200.0)
        };
        let mut content = String::new();
        if prose {
            for k in 0..10 {
                let line = "the paragraph runs on down this column";
                content += &text(8, 20.0, 258.0 - 10.0 * k as f64, line);
            }
            content += &text(10, lx, 272.0, "Sales by region, in units");
        }
        for (k, label) in labels[..rows].iter().enumerate() {
            content += &text(10, lx, y(k), label);
        }
        if !fill.is_empty() {
            content += "q /Fm1 Do Q\n";
        }
        for (k, value) in values[..rows].iter().enumerate() {
            content += &text(10, vx, y(k), value);
        }
        let form: String = bars
            .iter()
            .map(|&k| format!("{bx} {} {} 10 re f\n", y(k) - 1.0, 20 + 5 * k))
            .collect();
        let stream = |dict: &str, data: &str| -> Vec<u8> {
            format!(
                "<< {dict} /Length {} >>\nstream\n{data}\nendstream",
                data.len()
            )
            .into_bytes()
        };
        let objects: Vec<Vec<u8>> = vec![
            b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 300] /Resources << /Font << /F1 5 0 R \
               >> /XObject << /Fm1 6 0 R >> >> /Contents 4 0 R >>"
                .to_vec(),
            stream("", &content),
            b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
            stream(
                "/Type /XObject /Subtype /Form /BBox [0 0 612 300]",
                &format!("{fill} rg\n{form}"),
            ),
        ];
        extract_bytes(&pdf_from_objects(&objects))
            .expect("extracts")
            .pages[0]
            .tables
            .iter()
            .filter(|t| t.rule == ethos_parser_core::TABLE_DETECTION_TRACKS_V16)
            .map(|t| (t.rows, t.columns))
            .collect()
    };
    let (blue, every) = ("0.2 0.4 0.8", [0, 1, 2, 3, 4]);
    let premise = "the premise: nothing drawn, a table";
    assert_eq!(tracks("", &[], false, 5), [(5, 2)], "{premise}");
    assert!(tracks(blue, &every, false, 5).is_empty(), "a form's bars");
    assert_eq!(tracks("", &[], false, 4), [(4, 2)], "{premise}, four rows");
    assert!(
        tracks(blue, &[0], false, 4).is_empty(),
        "the first row's bar"
    );
    assert!(
        tracks(blue, &[3], false, 4).is_empty(),
        "the last row's bar"
    );
    let white = tracks("1 1 1", &every, false, 5);
    assert_eq!(white, [(5, 2)], "a form's bars painted white");
    assert_eq!(
        tracks("", &[], true, 5),
        [(5, 2)],
        "{premise}, beside prose"
    );
    assert!(
        tracks(blue, &every, true, 5).is_empty(),
        "a form's bars beside prose"
    );
}

/// **A bar chart whose last bars are each shorter than an em is read as a chart, whole** (decision
/// #173, QA round 3): a survey's seven answers on a fixed axis, three bars long and four under a
/// tenth of an inch, are refused as labels and values by the long bars, and the tail of short bars
/// no longer stands on its own as two columns written down the page, the row above it its header.
/// `bar-labels-v3` reads the chart's seven rows under its title.
#[test]
fn a_bar_chart_s_tail_of_short_bars_is_read_with_the_chart() {
    let text =
        |size: u32, x: f64, y: f64, s: &str| format!("BT /F1 {size} Tf {x} {y} Td ({s}) Tj ET\n");
    let answers = [
        ("Online", 62.0),
        ("In store", 41.0),
        ("By phone", 18.0),
        ("By post", 3.0),
        ("Other", 2.0),
        ("None", 1.0),
        ("Don't know", 1.0),
    ];
    let y = |k: usize| 492.0 - 20.0 * k as f64;
    let mut content = text(12, 72.0, 522.0, "How did you order? \\(% of respondents\\)");
    for (k, (label, _)) in answers.iter().enumerate() {
        content += &text(10, 72.0, y(k), label);
    }
    content += "0.9 0.5 0.1 rg\n";
    for (k, (_, share)) in answers.iter().enumerate() {
        content += &format!("160 {} {} 10 re f\n", y(k) - 1.0, share * 3.0);
    }
    content += "0 g\n";
    for (k, (_, share)) in answers.iter().enumerate() {
        content += &text(10, 164.0 + share * 3.0, y(k), &format!("{share}%"));
    }
    let objects: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 5 0 R \
           >> >> /Contents 4 0 R >>"
            .to_vec(),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        )
        .into_bytes(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
    ];
    let artifact = extract_bytes(&pdf_from_objects(&objects)).expect("extracts");
    let tables: Vec<(&str, u32)> = artifact.pages[0]
        .tables
        .iter()
        .map(|t| (t.rule.as_str(), t.rows))
        .collect();
    assert_eq!(
        tables,
        [(ethos_parser_core::TABLE_DETECTION_CHARTS_V3, 8)],
        "the chart's table, a header row over its seven answers"
    );
}

// -------------------------------------------------------------------------------------------
// 12. Which rule fired (v1-S2)
// -------------------------------------------------------------------------------------------

/// Every table names the rule that produced it, and a page with both kinds carries both.
///
/// `both-table-rules` paints a 2×2 grid with `re` and, lower down, lays a second 2×2 grid out by
/// text position alone. The profile can say which rules *ran*; only a per-table field can say
/// which one found any given table, and this is the fixture that makes the difference visible.
#[test]
fn a_page_with_both_kinds_of_grid_records_both_rules() {
    let a = extract_ok(engine_fx("both-table-rules"));
    let tables: Vec<_> = a.pages.iter().flat_map(|p| p.tables.iter()).collect();
    assert_eq!(tables.len(), 2, "one grid of each kind: {tables:?}");

    let ruled = tables
        .iter()
        .find(|t| t.rule == ethos_parser_core::TABLE_DETECTION_V14)
        .expect("the painted grid must be found by the ruled rule");
    let unruled = tables
        .iter()
        .find(|t| t.rule == ethos_parser_core::TABLE_DETECTION_UNRULED_V1)
        .expect("the aligned-text grid must be found by the alignment rule");

    assert_eq!((ruled.rows, ruled.columns), (2, 2));
    assert_eq!((unruled.rows, unruled.columns), (2, 2));

    // The text went where the document put it, and nowhere else. `DetectedTable` is
    // `pub(crate)` machinery rather than published API, so this reads the cells inline instead
    // of naming the type — the M7 freeze is not widened for a test's convenience.
    let mut ruled_text: Vec<&str> = ruled.cells.iter().map(|c| c.text.as_str()).collect();
    let mut unruled_text: Vec<&str> = unruled.cells.iter().map(|c| c.text.as_str()).collect();
    ruled_text.sort_unstable();
    unruled_text.sort_unstable();
    assert_eq!(ruled_text, vec!["R1", "R2", "R3", "R4"]);
    assert_eq!(unruled_text, vec!["Ua", "Ub", "Uc", "Ud"]);

    // Neither derivation claims the other's region.
    assert!(
        !(ruled.rect.x0 < unruled.rect.x1
            && unruled.rect.x0 < ruled.rect.x1
            && ruled.rect.y0 < unruled.rect.y1
            && unruled.rect.y0 < ruled.rect.y1),
        "two tables must not overlap: {:?} vs {:?}",
        ruled.rect,
        unruled.rect
    );

    for t in [ruled, unruled] {
        assert_eq!(
            t.check.outcome,
            ethos_parser_core::CheckStatus::Ok,
            "{:?}",
            t.check
        );
    }
}

/// Where both rules could describe one region, the **ruled** one wins and the other is dropped.
///
/// `ruled-wins-shared-region` paints a 2×2 grid whose four runs are also a flawless 2×2
/// alignment. Without arbitration that is two tables claiming the same cells; with it, one.
///
/// Ruled wins because a ruling line is evidence the author left and an alignment cluster is a
/// decision this engine made. The two grids are never averaged either — that would produce a
/// grid neither rule found, under a rule id that describes neither.
#[test]
fn where_both_rules_could_fire_the_ruled_one_wins() {
    let a = extract_ok(engine_fx("ruled-wins-shared-region"));
    let tables: Vec<_> = a.pages.iter().flat_map(|p| p.tables.iter()).collect();

    assert_eq!(
        tables.len(),
        1,
        "one region, one table — never one per rule: {tables:?}"
    );
    assert_eq!(
        tables[0].rule,
        ethos_parser_core::TABLE_DETECTION_V14,
        "the author drew this grid, so the author's derivation is the one kept"
    );
    assert_eq!((tables[0].rows, tables[0].columns), (2, 2));
    assert_eq!(tables[0].cells.len(), 4);
}

/// **The near miss is a non-event, and it is declared.**
///
/// `unruled-near-miss` is three rows and two columns of text — except that on the last row the
/// right-hand value sits five points off the column the other two share. Five points is past the
/// tolerance the rule folds together and under the gutter it requires between real columns, so
/// there is no table here.
///
/// The declaration is the other half. Without it, this page and a page of ordinary prose both
/// say `tables: []`, and only one of them means "a grid was implied here and judged incoherent".
#[test]
fn columns_that_almost_align_produce_no_table_and_say_why() {
    let a = extract_ok(engine_fx("unruled-near-miss"));

    for page in &a.pages {
        assert!(
            page.tables.is_empty(),
            "a near miss is not a table: {:?}",
            page.tables
        );
    }

    let refused = a
        .assurance
        .limitations
        .iter()
        .find(|l| l.code == ethos_parser_core::codes::UNRULED_TABLE_CANDIDATE_REFUSED)
        .expect("a refused candidate must be declared, not silently absent");

    assert_eq!(refused.scope, ethos_parser_core::LimitationScope::Document);
    assert!(
        refused.detail.contains("page 1"),
        "the declaration must say WHERE: {}",
        refused.detail
    );

    // Typed vocabulary, never a score (`docs/01-CONTRACT.md` §9). "Nearly a table" is a
    // confidence field wearing a different hat.
    let lower = refused.detail.to_ascii_lowercase();
    for scored in ["confidence", "probability", "score of", "likelihood"] {
        assert!(
            !lower.contains(scored),
            "`{scored}` in a refusal detail: {}",
            refused.detail
        );
    }
}

/// **A background panel is not evidence that a grid was drawn** (v1-S7b, `ruled-rects-v2`).
///
/// The whole-document proof of the defect `tables::a_background_panel_does_not_make_scattered_bars_a_grid`
/// pins in the unit tests. Under `ruled-rects-v1` this page emitted a 7 × 7 table holding 3 cells:
/// the three bars' edges cluster into a 49-face lattice, the panel covers every face so the
/// coherence precondition passed, and `detect_ruled` then discarded the panel again as "the table's
/// own border". A rectangle cannot be both the only evidence a face exists and not a cell.
///
/// Measured on the real thing before the fix: `cfpb-home-loan-toolkit` pages 22 and 23 paint a
/// 351 × 454 pt panel behind highlight bars and produced a 17 × 13 table holding 12 cells — on a
/// page whose structure tree declares no table at all — and a 23 × 8 against a tagged 5 × 3.
#[test]
fn a_background_panel_with_bars_on_it_is_not_a_table() {
    let a = extract_ok(engine_fx("background-panel-not-a-grid"));

    for page in &a.pages {
        assert!(
            page.tables.is_empty(),
            "a panel with bars on it is not a grid: {:?}",
            page.tables
        );
    }

    // **Refusing the grid must not cost the page its words.** A detector that got quieter by
    // dropping content would trade one defect for a worse one.
    let text: String = a
        .runs()
        .map(|r| r.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        text.contains("Panel text") && text.contains("and right"),
        "the page's runs must survive the refusal: {text:?}"
    );

    // **And the refusal is DECLARED.** Standing rule 3: a page where a grid was implied and
    // judged incoherent must not read the same as a page that painted nothing. Before v1-S7b the
    // ruled rule had no voice at all — every one of its refusals returned an empty vector and
    // said nothing — which went unnoticed because the coherence precondition it reports almost
    // never fired.
    let refused = a
        .assurance
        .limitations
        .iter()
        .find(|l| l.code == ethos_parser_core::codes::RULED_TABLE_CANDIDATE_REFUSED)
        .expect("a refused ruled candidate must be declared, not silently absent");

    assert_eq!(refused.scope, ethos_parser_core::LimitationScope::Document);
    assert!(
        refused.detail.contains("page 1"),
        "the declaration must say WHERE: {}",
        refused.detail
    );

    // Typed vocabulary, never a score (`docs/01-CONTRACT.md` §9), exactly as for the unruled one.
    let lower = refused.detail.to_ascii_lowercase();
    for scored in ["confidence", "probability", "score of", "likelihood"] {
        assert!(
            !lower.contains(scored),
            "`{scored}` in a refusal detail: {}",
            refused.detail
        );
    }
}

/// **The table v1-S8 exists to find: a grid drawn as bare stroked ruling lines.**
///
/// The whole-document proof of what `stroke_ruled::a_blank_cell_does_not_refuse_the_worksheet_it_sits_in`
/// pins in the unit tests, and the first fixture anywhere whose grid is drawn as two-point `m`/`l`
/// pairs. Every build from v1-S1 to v1-S7b emitted **nothing** here and declared
/// `stroke-ruled-tables-not-detected` while doing it.
///
/// Shaped after `cfpb-home-loan-toolkit` page 13, in the two respects that decided the slice: one
/// baseline rules three cells rather than four — the blank cell `stroke-ruled-v1` refused the whole
/// band over — and the three interior column rules are stroked while the two outer ones are not.
#[test]
fn a_grid_drawn_as_stroked_ruling_lines_is_a_table() {
    let a = extract_ok(engine_fx("stroke-ruled-worksheet"));

    let tables: Vec<_> = a.pages.iter().flat_map(|p| p.tables.iter()).collect();
    assert_eq!(tables.len(), 1, "one band, one table: {tables:?}");
    let t = tables[0];
    assert_eq!(t.rule, ethos_parser_core::TABLE_DETECTION_STROKE_V2);

    // **Five baselines bound FOUR rows.** The page shows five, and the top one's upper edge was
    // never drawn — step 4 does not supply it. This is `undrawn-table-edges-not-supplied` on a
    // document small enough to read by hand, and it is the same offset the real page 13 has.
    assert_eq!((t.rows, t.columns), (4, 4));
    assert_eq!(t.cells.len(), 16);

    // The heading row sits ABOVE the topmost rule, so it is outside the table entirely rather
    // than pulled into it — nothing is claimed that the ink did not bound.
    let text: String = t.cells.iter().map(|c| c.text.as_str()).collect();
    assert!(
        !text.contains("Item"),
        "the unbounded heading row is not a row: {text:?}"
    );
    assert!(
        text.contains("Lender") && text.contains("Rate") && text.contains("Term"),
        "the bounded rows are: {text:?}"
    );

    // Fabrication 0, the S1 invariant, on the newest rule.
    for page in &a.pages {
        for table in &page.tables {
            for cell in &table.cells {
                let from_runs: String = cell
                    .run_indices
                    .iter()
                    .filter_map(|i| page.runs.get(*i))
                    .map(|r| r.text.as_str())
                    .collect();
                assert_eq!(from_runs, cell.text, "a cell's text is its runs, always");
            }
        }
    }

    // The profile no longer claims it cannot do this.
    assert!(
        !a.assurance
            .limitations
            .iter()
            .any(|l| l.code == "stroke-ruled-tables-not-detected"),
        "a build that emits stroke-ruled tables must not declare it cannot"
    );
}

/// **The same horizontal ink with no vertical rules is not a grid.**
///
/// Byte for byte the rules of `stroke-ruled-worksheet` and none of its uprights, so the band and
/// its column lines are built identically and the only difference is whether the author drew the
/// boundaries. `stroke-ruled-v1` emitted six tables on `cfpb-home-loan-toolkit`'s Closing
/// Disclosure pages on exactly this evidence.
#[test]
fn rules_that_end_at_a_common_x_are_not_a_column_the_author_drew() {
    let a = extract_ok(engine_fx("stroke-ruled-columns-not-drawn"));
    assert!(
        a.pages.iter().all(|p| p.tables.is_empty()),
        "no vertical ink, no columns: {:?}",
        a.pages
            .iter()
            .flat_map(|p| p.tables.iter())
            .collect::<Vec<_>>()
    );

    // Refusing must not cost the page its words.
    let text: String = a
        .runs()
        .map(|r| r.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    assert!(text.contains("Lender") && text.contains("Rate"), "{text:?}");

    // **And the refusal is DECLARED** — standing rule 3. The parked `stroke-ruled-v1` had no
    // wiring for this at all and declined bands in silence; that was a precondition of shipping.
    let refused = a
        .assurance
        .limitations
        .iter()
        .find(|l| l.code == ethos_parser_core::codes::STROKE_RULED_TABLE_CANDIDATE_REFUSED)
        .expect("a refused stroke-ruled candidate must be declared, not silently absent");
    assert_eq!(refused.scope, ethos_parser_core::LimitationScope::Document);
    assert!(
        refused.detail.contains("page 1"),
        "the declaration must say WHERE: {}",
        refused.detail
    );
    let lower = refused.detail.to_ascii_lowercase();
    for scored in ["confidence", "probability", "score of", "likelihood"] {
        assert!(!lower.contains(scored), "`{scored}` in: {}", refused.detail);
    }
}

/// **A form's field boxes are not a table**, and this is why `irs-form-1040-2025` stays at zero.
///
/// A stroked 2 × 2 whose four faces are also four widget `/Rect`s. Under step 5 alone this is a
/// perfectly good grid — its column rule is drawn — and it is refused on whose rectangle it is.
/// The contrast that makes the rule a rule rather than a veto on forms is
/// `stroke-ruled-worksheet`, which has no widgets, and the real `cfpb-home-loan-toolkit` page 13,
/// which carries 25 of them inset inside its printed cells and is still a table.
#[test]
fn a_grid_of_form_field_boxes_is_not_a_table() {
    let a = extract_ok(engine_fx("stroke-ruled-field-boxes"));
    assert!(
        a.pages.iter().all(|p| p.tables.is_empty()),
        "the boxes are the fields' own: {:?}",
        a.pages
            .iter()
            .flat_map(|p| p.tables.iter())
            .collect::<Vec<_>>()
    );

    // The widgets themselves are still nodes — this refuses a TABLE, it does not drop content.
    let fields: usize = a
        .pages
        .iter()
        .map(|p| {
            p.objects
                .iter()
                .filter(|o| {
                    matches!(
                        o.attributes,
                        ethos_parser_core::NodeAttributes::FormField(_)
                    )
                })
                .count()
        })
        .sum();
    assert_eq!(fields, 4, "four widgets, four nodes");

    let refused = a
        .assurance
        .limitations
        .iter()
        .find(|l| l.code == ethos_parser_core::codes::STROKE_RULED_TABLE_CANDIDATE_REFUSED)
        .expect("the refusal is the informative part of finding nothing here");
    assert!(
        refused.detail.contains("form field"),
        "the declaration must name WHY: {}",
        refused.detail
    );
}

/// **A page whose lines cost too much to compare reads no line chart and says so** (decision #215).
/// Both pages draw one chart, a number at each of its five points and a year under each; the second
/// also strokes lines of forty points, each point at one of two heights, so every line is near every
/// other and no two are the same. Its text is read whole, and the first page's chart as it is alone.
#[test]
fn a_page_of_lines_past_what_it_is_given_declares_its_line_charts_unread() {
    let mut chart = "0 0 0.9 RG 50 50 m 100 60 l 150 70 l 200 80 l 250 90 l S BT".to_string();
    let mut show = |x: i32, y: i32, text: &str| {
        chart.push_str(&format!(" /F1 6 Tf 1 0 0 1 {x} {y} Tm ({text}) Tj"));
    };
    show(110, 115, "Wages growth");
    for i in 0..5 {
        show(45 + 50 * i, 53 + 10 * i, &format!("4.{}", 1 + 2 * i));
        show(43 + 50 * i, 30, &(2020 + i).to_string());
    }
    chart.push_str(" ET");
    let crowd = |lines: usize| {
        let (mut seed, mut drawn) = (0x2545_f491_4f6c_dd1d_u64, String::new());
        for _ in 0..lines {
            for x in 0..40 {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                let op = if x == 0 { 'm' } else { 'l' };
                drawn.push_str(&format!("{} {} {op} ", 60 + 4 * x, 128 + 4 * (seed >> 63)));
            }
        }
        format!("{drawn}S {chart}")
    };
    let read = |second: &str| extracted(&pdf_of_pages(&[&chart, second])).expect("extracts");
    let stopped = ethos_parser_core::codes::LINE_CHART_RULE_STOPPED;
    let said = |a: &ExtractArtifact| {
        let mut said = a.assurance.limitations.iter().filter(|l| l.code == stopped);
        (said.next().map(|l| l.detail.clone()), said.count())
    };

    let few = read(&crowd(20));
    assert_eq!(said(&few), (None, 0));
    let many = read(&crowd(900));
    let (detail, again) = said(&many);
    let detail = detail.expect("the page whose line chart was not read is declared");
    assert!(
        detail.contains("On 1 page(s)") && detail.contains("no table: 2."),
        "{detail}"
    );
    assert!(
        detail.contains(ethos_parser_core::TABLE_DETECTION_LINES_V1),
        "{detail}"
    );
    assert_eq!(again, 0, "once for the document");

    let tables = |a: &ExtractArtifact| a.pages.iter().map(|p| p.tables.len()).collect::<Vec<_>>();
    assert_eq!((tables(&few), tables(&many)), (vec![1, 1], vec![1, 0]));
    // The same words: a table's are read together, so their order is its own.
    let text = |a: &ExtractArtifact| -> std::collections::BTreeSet<String> {
        a.pages[1].runs.iter().map(|r| r.text.clone()).collect()
    };
    assert_eq!(text(&few), text(&many));
    assert_eq!(text(&many).len(), 11);
}

/// A page that implies nothing grid-shaped declares **no** refusal.
///
/// The other half of the near-miss disclosure. If every document carried it, it would carry no
/// information — which is exactly what was wrong with the blanket `unruled-tables-not-detected`
/// this slice retired.
#[test]
fn a_page_with_no_candidate_declares_no_refusal() {
    let a = extract_ok(conformance("synthetic/simple-text/document.pdf"));
    assert!(
        !a.assurance
            .limitations
            .iter()
            .any(|l| l.code == ethos_parser_core::codes::UNRULED_TABLE_CANDIDATE_REFUSED),
        "nothing was refused here, so nothing may say it was"
    );
    assert!(
        !a.assurance
            .limitations
            .iter()
            .any(|l| l.code == ethos_parser_core::codes::TRACKS_TABLE_CANDIDATE_REFUSED),
        "the tracks rule grew no candidate here either, so it may not say it refused one"
    );
}

/// **The tracks rule names the clause that declined a candidate** (decision #182).
///
/// Two columns of prose are the shape this rule must refuse and the shape it refused in silence:
/// its lines share tracks, so a candidate grows, and a clause of the rule then rejects it. Before
/// this code a reader of the artifact saw `tables: []` and a refusal from `unruled-align-v1`,
/// which is a reason from a rule that was not the one that declined — on the three corpora
/// measured for decision #182, 189 documents that hold a table and emit none declared exactly
/// that, and on 187 of them this rule ran and said nothing.
///
/// **The clause, not merely the fact.** A single undifferentiated "tracks declined" would leave
/// the next reader as blind as silence did: what a fix needs to know is which precondition
/// rejected which shape, which is what the detail carries per page.
#[test]
fn a_refused_tracks_candidate_names_its_clause() {
    let a = extract_ok(engine_fx("two-column-14-lines"));

    for page in &a.pages {
        assert!(
            page.tables.is_empty(),
            "two columns of prose are not a table: {:?}",
            page.tables
        );
    }

    let refused = a
        .assurance
        .limitations
        .iter()
        .find(|l| l.code == ethos_parser_core::codes::TRACKS_TABLE_CANDIDATE_REFUSED)
        .expect("a candidate the tracks rule refused must be declared, not silently dropped");

    assert_eq!(refused.scope, ethos_parser_core::LimitationScope::Document);
    assert!(
        refused.detail.contains("page 1"),
        "the declaration must say WHERE: {}",
        refused.detail
    );
    assert!(
        refused
            .detail
            .contains(ethos_parser_core::TABLE_DETECTION_TRACKS_V16),
        "the declaration must name the rule whose clause declined: {}",
        refused.detail
    );
    // The clause is the information. One of the rule's own named clauses must appear.
    let clauses = [
        "rows under the floor",
        "a pair of rows",
        "an empty cell",
        "a list's bullets",
        "a list or a table of contents",
        "titles led to their page numbers",
        "rows not at one pitch",
        "columns of prose",
        "no row order the page states",
        "a grid the record cannot carry",
    ];
    assert!(
        clauses.iter().any(|c| refused.detail.contains(c)),
        "the declaration must name the CLAUSE that declined, not merely that something did: {}",
        refused.detail
    );

    // Typed vocabulary, never a score (`docs/01-CONTRACT.md` §9), exactly as the other three.
    let lower = refused.detail.to_ascii_lowercase();
    for scored in ["confidence", "probability", "score of", "likelihood"] {
        assert!(
            !lower.contains(scored),
            "`{scored}` in a refusal detail: {}",
            refused.detail
        );
    }
}

/// **The 1040 does not acquire a fabricated lattice from alignment.**
///
/// v1-S1 measured the rectangle version of this mistake: one lattice built from every rectangle
/// on this form gave a 662-cell table with a cell spanning 75 rows by 45 columns, and Ethos
/// rejected the artifact outright. Alignment is the same mistake with a different input — the
/// form's labels and values imply a lattice of tens of thousands of faces — and the coherence
/// precondition is what refuses it.
///
/// Measured: page 1 implies 23 276 faces from 1 146 runs, page 2 implies 10 848 from 830.
#[test]
fn the_tax_form_does_not_become_an_alignment_lattice() {
    let a = extract_ok(path_in("benchmark", "irs-form-1040-2025.pdf"));

    for page in &a.pages {
        for t in &page.tables {
            // If this form ever does yield a table, it must be a real one — never the 75×45 cell.
            assert!(
                t.rows <= 64 && t.columns <= 64,
                "page {}: a {}x{} lattice on a tax form is the v1-S1 fabrication returning",
                page.index,
                t.rows,
                t.columns
            );
            for c in &t.cells {
                assert!(
                    c.position.rowspan <= 8 && c.position.colspan <= 8,
                    "page {}: a cell spanning {}x{} is not a cell",
                    page.index,
                    c.position.rowspan,
                    c.position.colspan
                );
            }
        }
    }

    let total: usize = a.pages.iter().map(|p| p.tables.len()).sum();
    assert_eq!(
        total, 0,
        "this form implies no coherent grid and must yield no table; if a later rule change \
         makes it yield one, that is a deliberate decision needing its own evidence"
    );

    // And it says it looked and refused, rather than staying silent about it.
    assert!(
        a.assurance
            .limitations
            .iter()
            .any(|l| l.code == ethos_parser_core::codes::UNRULED_TABLE_CANDIDATE_REFUSED),
        "the refusal is the informative part of finding nothing here"
    );
}

/// **Fabrication 0, over the unruled goldens too.**
///
/// The v1-S1 property, widened to every table this engine emits regardless of which rule found
/// it: a cell's text is exactly the concatenation of the runs assigned to it, in order, and never
/// a novel string.
#[test]
fn no_table_cell_carries_text_the_document_did_not_put_there() {
    // `ruled-table-overlap` was on this list until v2-S20 and is not any more: the ruled rule
    // now refuses a grid whose structural cross-check rejects it, so that fixture emits no table
    // and there is no cell here to check. It is not left in with a weakened assertion — a test
    // that tolerates zero tables is a test that would keep passing if the detector stopped
    // working. See `the_locator_cross_check_agrees_on_the_golden_and_the_hostile_grid_is_refused`.
    for fixture in [
        "ruled-table-grid",
        "both-table-rules",
        "ruled-wins-shared-region",
    ] {
        let a = extract_ok(engine_fx(fixture));
        assert_cells_are_concatenations(&a, fixture);
    }
    let a = extract_ok(conformance("synthetic/table-regular-grid/document.pdf"));
    assert_cells_are_concatenations(&a, "table-regular-grid");
}

fn assert_cells_are_concatenations(a: &ExtractArtifact, what: &str) {
    let mut seen_a_table = false;
    for page in &a.pages {
        for t in &page.tables {
            seen_a_table = true;
            for c in &t.cells {
                let expected: String = c
                    .run_indices
                    .iter()
                    .map(|i| page.runs[*i].text.as_str())
                    .collect();
                assert_eq!(
                    c.text, expected,
                    "{what}: cell ({}, {}) under `{}` carries text that is not its runs",
                    c.position.row, c.position.column, t.rule
                );
                if c.run_indices.is_empty() {
                    assert!(
                        c.text.is_empty(),
                        "{what}: a cell enclosing no run must be EMPTY, never borrowed from a \
                         neighbour"
                    );
                }
            }
        }
    }
    assert!(seen_a_table, "{what}: expected at least one table to check");
}

// -------------------------------------------------------------------------------------------
// 13. The tagged-structure tree (v1-S3)
// -------------------------------------------------------------------------------------------

/// **The `structural_locators` proof.** Both halves, because one without the other proves nothing.
///
/// A capability that says *this profile looks* is proven by a document where looking finds
/// something **and** a document where it finds nothing. A test that only checked the first could
/// be satisfied by an engine that invents roles; a test that only checked the second could be
/// satisfied by one that never looks at all.
#[test]
fn the_structure_tree_supplies_role_paths_and_absence_stays_absent() {
    use ethos_parser_core::StructuralLocator;

    // Half one: a tagged document yields the roles ITS OWN TREE gives.
    let tagged = extract_ok(engine_fx("tagged-structure-roles"));
    let bound: Vec<&std::sync::Arc<ethos_parser_core::PdfTaggedLocator>> = runs(&tagged)
        .iter()
        .filter_map(|r| match &r.structural {
            Some(StructuralLocator::PdfTagged(t)) => Some(t),
            _ => None,
        })
        .collect();
    assert_eq!(bound.len(), 2, "two runs are cited by the tree");
    for t in &bound {
        assert_eq!(
            t.role_path,
            vec!["Document".to_string(), "P".to_string()],
            "the path is the one the document wrote, root first"
        );
    }
    assert!(
        tagged.assurance.capabilities.structural_locators,
        "the capability is what this test proves"
    );

    // Half two: an untagged document gains nothing, with the machinery present and running.
    let untagged = extract_ok(conformance("synthetic/simple-text/document.pdf"));
    for r in runs(&untagged) {
        assert!(
            r.structural.is_none(),
            "an untagged document must gain no role: {:?}",
            r.structural
        );
    }
    let codes: Vec<&str> = untagged
        .assurance
        .limitations
        .iter()
        .map(|l| l.code.as_str())
        .collect();
    assert!(
        codes.contains(&ethos_parser_core::codes::UNTAGGED_STRUCTURE_TREE_ABSENT),
        "and must say why it found none: {codes:?}"
    );
    assert!(
        !codes.contains(&ethos_parser_core::codes::STRUCTURAL_LOCATORS_NOT_CLAIMED),
        "the false-capability partner is retired now that the tree is read: {codes:?}"
    );
}

/// **Four states, four meanings.** A tagged document is not uniformly tagged.
///
/// `tagged-structure-roles` carries one run of each, and collapsing any two would lose something
/// real: "outside the tree", "not marked at all", and "marked as furniture" are three different
/// statements about one page.
#[test]
fn every_structural_locator_state_is_distinguishable() {
    use ethos_parser_core::StructuralLocator;

    let a = extract_ok(engine_fx("tagged-structure-roles"));
    let by_text = |t: &str| {
        runs(&a)
            .into_iter()
            .find(|r| r.text == t)
            .unwrap_or_else(|| panic!("no run reading {t:?}"))
            .structural
            .clone()
    };

    match by_text("First paragraph") {
        Some(StructuralLocator::PdfTagged(t)) => {
            assert_eq!(t.mcid, 0);
            assert_eq!(t.role_path, vec!["Document", "P"]);
            assert!(
                t.standard_role_path.is_none(),
                "nothing was remapped, so no remapped path is emitted"
            );
        }
        other => panic!("cited content must bind: {other:?}"),
    }

    // Marked with an id the tree never mentions. A SMALLER claim than a role path, and the
    // difference is preserved rather than smoothed over.
    assert_eq!(
        by_text("Marked but unclaimed"),
        Some(StructuralLocator::PdfMcid(5)),
        "an id no structure element claims stays a bare id"
    );

    // Page furniture. Present in the artifact, flagged — never deleted.
    match by_text("Running head") {
        Some(StructuralLocator::PdfArtifact(_)) => {}
        other => panic!("an /Artifact sequence must be flagged as one: {other:?}"),
    }

    // The page marked nothing here, so there is nothing to report.
    assert_eq!(by_text("Never marked"), None);

    // **The artifact run is still in the node list.** A reader that drops running heads has
    // silently edited the document (parity checklist O21/O22), and the edit is undetectable
    // downstream.
    let texts: Vec<&str> = runs(&a).iter().map(|r| r.text.as_str()).collect();
    assert!(
        texts.contains(&"Running head"),
        "artifact content is classified, never dropped: {texts:?}"
    );
    assert_eq!(texts.len(), 5, "every run survives: {texts:?}");
}

/// **A run outside marked content does not make the document untagged.**
///
/// Two absences that must never be conflated: this document HAS a tree, and one of its runs sits
/// outside it. Reporting `untagged-structure-tree-absent` here would be false.
#[test]
fn an_unmarked_run_in_a_tagged_document_is_not_an_untagged_document() {
    let a = extract_ok(engine_fx("tagged-structure-roles"));
    let codes: Vec<&str> = a
        .assurance
        .limitations
        .iter()
        .map(|l| l.code.as_str())
        .collect();

    assert!(
        !codes.contains(&ethos_parser_core::codes::UNTAGGED_STRUCTURE_TREE_ABSENT),
        "this document carries a tree; only its coverage is partial: {codes:?}"
    );
    assert!(
        codes.contains(&ethos_parser_core::codes::STRUCTURE_MCID_UNBOUND),
        "and the partial coverage is what gets declared: {codes:?}"
    );
}

/// **The join is exact.** An id the tree does not cite binds nothing, and binds nothing *nearby*.
#[test]
fn the_mcid_join_is_exact_equality_and_never_nearest_match() {
    use ethos_parser_core::StructuralLocator;

    let a = extract_ok(engine_fx("tagged-structure-roles"));
    // The tree cites 0 and 1. The content stream also marks 5. A nearest-match join would give
    // run 5 the role path of the closest cited id; an exact one gives it nothing.
    let unbound = runs(&a)
        .into_iter()
        .find(|r| r.mcid == Some(5))
        .expect("the fixture marks mcid 5");
    assert_eq!(
        unbound.structural,
        Some(StructuralLocator::PdfMcid(5)),
        "5 is not 0 and is not 1, so it binds to neither"
    );

    // And every bound run's locator names its own id, not a neighbour's.
    for r in runs(&a) {
        if let Some(StructuralLocator::PdfTagged(t)) = &r.structural {
            assert_eq!(
                Some(t.mcid),
                r.mcid,
                "a bound locator must carry the id that bound it"
            );
        }
    }
}

/// **`/RoleMap` is read as data; an unmapped custom type is never guessed at.**
#[test]
fn a_role_map_is_applied_and_an_unmapped_role_stays_itself() {
    use ethos_parser_core::StructuralLocator;

    let a = extract_ok(engine_fx("tagged-rolemap"));
    let tagged = |text: &str| match runs(&a)
        .into_iter()
        .find(|r| r.text == text)
        .unwrap_or_else(|| panic!("no run reading {text:?}"))
        .structural
        .clone()
    {
        Some(StructuralLocator::PdfTagged(t)) => t,
        other => panic!("{text:?} must be bound: {other:?}"),
    };

    // /Para -> /P, because the document's own /RoleMap says so.
    let mapped = tagged("Mapped to P");
    assert_eq!(
        mapped.role_path,
        vec!["Document", "Para"],
        "the raw path is never laundered: a consumer sees what the file says"
    );
    assert_eq!(
        mapped.standard_role_path.as_deref(),
        Some(["Document".to_string(), "P".to_string()].as_slice()),
        "and the mapped path rides alongside, present because a mapping applied"
    );

    // /Odd maps to nothing, so it stays /Odd. Deciding it "must mean" /P because it sits where a
    // paragraph would is precisely the inference this slice refuses.
    let unmapped = tagged("Not mapped");
    assert_eq!(unmapped.role_path, vec!["Document", "Odd"]);
    assert!(
        unmapped.standard_role_path.is_none(),
        "no mapping applied, so no mapped path is invented: {:?}",
        unmapped.standard_role_path
    );
}

/// **A `/K` cycle is refused by name**, not walked and not half-reported.
#[test]
fn a_cyclic_structure_tree_fails_closed() {
    let path = engine_fx("tagged-cycle");
    let profile = Profile::default();
    let doc = Document::open(&path, &profile).expect("the document itself is well formed");

    let e = ethos_parser_pdf::extract(&doc, &profile)
        .expect_err("a tree that does not terminate must not produce an artifact");

    assert_eq!(e.code(), "malformed", "got {e}");
    let msg = e.to_string();
    assert!(
        msg.contains("cycle") || msg.contains("cycles"),
        "the refusal must name what was wrong: {msg}"
    );
}

/// **Tagged and geometric agree**, and the agreement means something because the halves are
/// independent.
#[test]
fn a_tagged_table_that_matches_the_painted_grid_checks_ok() {
    use ethos_parser_core::TaggedGridStatus;

    let a = extract_ok(engine_fx("tagged-table-agrees"));
    let tables: Vec<_> = a.pages.iter().flat_map(|p| p.tables.iter()).collect();
    assert_eq!(tables.len(), 1);
    let t = tables[0];

    assert_eq!((t.rows, t.columns), (2, 2));
    assert_eq!(t.rule, ethos_parser_core::TABLE_DETECTION_V14);

    let check = t
        .tagged_check
        .as_ref()
        .expect("the tree describes a table here, so the check runs");
    assert_eq!(check.check_id, ethos_parser_core::TAGGED_GRID_CHECK_V1);
    assert_ne!(
        check.check_id,
        ethos_parser_core::LOCATOR_CHECK_V1,
        "this is a second check, not a widening of the first"
    );
    assert_eq!(check.outcome, TaggedGridStatus::Ok, "{check:?}");

    // Both cross-checks pass, and they are asking different questions.
    assert_eq!(t.check.outcome, ethos_parser_core::CheckStatus::Ok);

    // **No double-emission** (v2-S24). The tree's `/Table` was MATCHED by the painted grid, so it
    // paired in the Some arm and is recorded as this geometric table's `tagged_check`. It must NOT
    // also be emitted as a `tagged-tables-v2` table: a gold `/Table` reaches the artifact once,
    // geometrically OR tagged, never both. The tagged emit fires only in the None arm, which this
    // page never reaches.
    let tagged: usize = a.pages.iter().map(|p| p.tagged_tables.len()).sum();
    assert_eq!(
        tagged, 0,
        "the tree's /Table paired with the detected grid, so it must not ALSO be emitted as a \
         tagged table — that is the double-emission the None-arm guard prevents"
    );
}

/// **Tagged and geometric disagree**: named, counted, and nothing repaired.
#[test]
fn a_tagged_table_that_contradicts_the_painted_grid_reports_a_mismatch() {
    use ethos_parser_core::{TaggedGridFault, TaggedGridStatus};

    let a = extract_ok(engine_fx("tagged-table-disagrees"));
    let tables: Vec<_> = a.pages.iter().flat_map(|p| p.tables.iter()).collect();
    assert_eq!(tables.len(), 1);
    let t = tables[0];

    // **Nothing was repaired.** The detector found a 2x2 and still reports a 2x2; the tree's
    // claim of a third row is recorded beside it rather than adopted.
    assert_eq!(
        (t.rows, t.columns),
        (2, 2),
        "the geometric grid is untouched by the disagreement"
    );
    assert_eq!(t.cells.len(), 4);

    let check = t.tagged_check.as_ref().expect("the check must run");
    match &check.outcome {
        TaggedGridStatus::Mismatch { faults } => {
            assert!(
                faults.iter().any(|f| matches!(
                    f,
                    TaggedGridFault::RowCountDiffers {
                        tagged: 3,
                        detected: 2
                    }
                )),
                "the row disagreement must be named: {faults:?}"
            );
            assert!(
                faults
                    .iter()
                    .any(|f| matches!(f, TaggedGridFault::SlotOnlyInTagged(_))),
                "and the slots only the tree claims: {faults:?}"
            );
        }
        other => panic!("expected a mismatch, got {other:?}"),
    }

    // The tree cited two content items the page never marked. Counted, never filled with a
    // fabricated run.
    let codes: Vec<&str> = a
        .assurance
        .limitations
        .iter()
        .map(|l| l.code.as_str())
        .collect();
    assert!(
        codes.contains(&ethos_parser_core::codes::STRUCTURE_ITEM_WITHOUT_CONTENT),
        "{codes:?}"
    );
    assert_eq!(
        runs(&a).len(),
        4,
        "no run was invented to satisfy the tree's extra citations"
    );
}

/// **The tagged check is absent where the tree says nothing** — absent, not `Ok`.
#[test]
fn a_table_with_no_tagged_counterpart_carries_no_tagged_check() {
    let a = extract_ok(engine_fx("ruled-table-grid"));
    for page in &a.pages {
        for t in &page.tables {
            assert!(
                t.tagged_check.is_none(),
                "an untagged document's table has nothing to compare against, and `Ok` would \
                 claim an agreement that was never tested"
            );
        }
    }
}

/// **Earlier slices are untouched by reading the tree.**
///
/// S3 attaches addresses. It does not reorder nodes, and it does not let tags nudge a detector:
/// using the tree to "fix" an unruled near miss or to find a table on the 1040 is exactly the
/// scope creep this asserts against.
#[test]
fn reading_the_structure_tree_changes_no_earlier_slices_answer() {
    // S2's golden is still a 3x2 unruled table.
    let golden = extract_ok(conformance("synthetic/table-regular-grid/document.pdf"));
    let t: Vec<_> = golden.pages.iter().flat_map(|p| p.tables.iter()).collect();
    assert_eq!(t.len(), 1);
    assert_eq!((t[0].rows, t[0].columns), (3, 2));
    assert_eq!(t[0].rule, ethos_parser_core::TABLE_DETECTION_UNRULED_V1);

    // The near miss is still a near miss; tags did not rescue it (there are none).
    let near = extract_ok(engine_fx("unruled-near-miss"));
    assert!(near.pages.iter().all(|p| p.tables.is_empty()));

    // two-columns is still not a table, and its order is still the reading-order rule's answer
    // rather than the tag tree's.
    //
    // **Updated at v1-S5**, which is what this assertion was always waiting for: the expected
    // sequence used to be the content stream's, because no rule reordered it. It is now
    // column-major, and the point of the test is unchanged — S3 did not do that, the geometric
    // rule did. `/K` order is still not a sorter, and `structure.rs` still contains no sort.
    let two = extract_ok(conformance("synthetic/two-columns/document.pdf"));
    assert_eq!(
        two.reading_order_rule,
        ethos_parser_core::READING_ORDER_RULE_V5
    );
    let texts: Vec<&str> = runs(&two).iter().map(|r| r.text.as_str()).collect();
    assert_eq!(
        texts,
        vec!["Left top", "Left bottom", "Right top", "Right bottom"],
        "the order came from the page's whitespace; this document is untagged, so the structure \
         tree could not have produced it even if it were consulted"
    );
    assert!(two.pages.iter().all(|p| p.tables.is_empty()));

    // And the 1040 still yields no table.
    let form = extract_ok(path_in("benchmark", "irs-form-1040-2025.pdf"));
    assert_eq!(form.pages.iter().map(|p| p.tables.len()).sum::<usize>(), 0);
}

// -------------------------------------------------------------------------------------------
// 14. Forms and annotations (v1-S4)
// -------------------------------------------------------------------------------------------

/// Every string a form field or annotation carries, on one document.
fn object_texts(a: &ExtractArtifact) -> Vec<String> {
    a.pages
        .iter()
        .flat_map(|p| p.objects.iter())
        .map(|o| o.text.clone())
        .filter(|t| !t.is_empty())
        .collect()
}

/// **The `form_fields` proof, and the rule this whole slice exists to enforce.**
///
/// A field's `/V` lives in a dictionary. Nothing in the page's content stream draws it, so if it
/// ever turned up in a `text_run` that would mean this engine had copied it there — the LiteParse
/// defect (checklist L13), where a widget's value becomes indistinguishable from the page's own
/// words and a citation "grounded in the document" is really grounded in a form control.
///
/// The fixture's page draws the *label* and nothing else, so the value has no innocent route into
/// the runs. Both halves of the capability are proved here: found where there is a form, absent
/// where there is not, with the flag true either way.
#[test]
fn a_form_fields_value_is_a_node_and_never_a_text_run() {
    let a = extract_ok(engine_fx("form-field-value"));

    let fields: Vec<_> = a
        .pages
        .iter()
        .flat_map(|p| p.objects.iter())
        .filter(|o| {
            matches!(
                o.attributes,
                ethos_parser_core::NodeAttributes::FormField(_)
            )
        })
        .collect();
    assert_eq!(
        fields.len(),
        1,
        "one widget is one node, not a field plus a clone"
    );

    let ethos_parser_core::NodeAttributes::FormField(attrs) = &fields[0].attributes else {
        unreachable!("filtered above")
    };
    assert_eq!(attrs.field_name.as_deref(), Some("applicant_name"));
    assert_eq!(attrs.field_type.as_deref(), Some("Tx"));
    assert_eq!(
        attrs.value,
        ethos_parser_core::FieldValue::Text("Wendell Ashcroft-Byrne".into())
    );
    assert_eq!(fields[0].text, "Wendell Ashcroft-Byrne");
    // `/Ff 2` is bit 2, "required".
    assert_eq!(attrs.flags, vec!["required".to_string()]);

    // **The assertion the slice is for.** No run carries the value, and none contains it.
    for r in runs(&a) {
        assert_ne!(
            r.text, "Wendell Ashcroft-Byrne",
            "a field value is not page text"
        );
        assert!(
            !r.text.contains("Ashcroft"),
            "no fragment of a field value may reach the text layer: {:?}",
            r.text
        );
    }
    // The printed label IS page text and stays one — the rule is about where a value is read
    // from, not a claim that nothing near a widget can be a run.
    assert!(runs(&a).iter().any(|r| r.text == "Applicant name:"));

    // Half two of the capability: a document with no form yields none, flag still true.
    let none = extract_ok(conformance("synthetic/simple-text/document.pdf"));
    assert!(none.assurance.capabilities.form_fields);
    assert!(
        none.pages.iter().all(|p| p.objects.is_empty()),
        "no form means no field nodes — looked and found none, not a missing capability"
    );
}

/// **The `annotations` proof.** A comment is not the page's words.
///
/// Same rule from the other side: `/Contents` is a reviewer's text laid *over* a document, and a
/// consumer that cannot tell it from the document's own words cannot safely cite either.
#[test]
fn an_annotations_contents_is_a_node_and_never_a_text_run() {
    let a = extract_ok(engine_fx("annotation-contents"));

    let annots: Vec<_> = a
        .pages
        .iter()
        .flat_map(|p| p.objects.iter())
        .filter(|o| {
            matches!(
                o.attributes,
                ethos_parser_core::NodeAttributes::Annotation(_)
            )
        })
        .collect();
    assert_eq!(annots.len(), 2);

    let texts = object_texts(&a);
    assert!(texts.contains(&"Check this figure against the appendix".to_string()));

    for r in runs(&a) {
        for t in &texts {
            assert_ne!(&r.text, t, "an annotation's text is never a run");
            assert!(
                !r.text.contains("appendix") && !r.text.contains("Withheld"),
                "no annotation text may reach the text layer: {:?}",
                r.text
            );
        }
    }

    // Subtype and author come through verbatim.
    let ethos_parser_core::NodeAttributes::Annotation(first) = &annots[0].attributes else {
        unreachable!()
    };
    assert_eq!(first.subtype, "Text");
    assert_eq!(first.title.as_deref(), Some("Reviewer"));
    assert_eq!(first.name.as_deref(), Some("note-1"));

    // Half two: a document with no annotations, capability still true.
    let none = extract_ok(conformance("synthetic/simple-text/document.pdf"));
    assert!(none.assurance.capabilities.annotations);
    assert!(none.pages.iter().all(|p| p.objects.is_empty()));
}

/// **A hidden annotation is flagged, never deleted.**
///
/// `/F` bit 2 asks a viewer not to draw it. That is a rendering instruction, not permission to
/// remove content from the record — the parity checklist's O21 is exactly this: report, do not
/// drop. A reader that honoured the flag by deleting would produce an artifact that is silently
/// missing text, with nothing to say so.
#[test]
fn a_hidden_annotation_is_still_a_node_carrying_its_flag() {
    let a = extract_ok(engine_fx("annotation-contents"));

    let hidden: Vec<_> = a
        .pages
        .iter()
        .flat_map(|p| p.objects.iter())
        .filter(|o| match &o.attributes {
            ethos_parser_core::NodeAttributes::Annotation(x) => {
                x.flags.contains(&"hidden".to_string())
            }
            _ => false,
        })
        .collect();

    assert_eq!(
        hidden.len(),
        1,
        "the hidden annotation must survive the walk"
    );
    assert_eq!(hidden[0].text, "Withheld pending legal review");
}

/// **An unresolvable `/Parent` is declared, not repaired.**
///
/// LiteParse repairs orphaned widgets in memory and always flattens. Here the widget is emitted
/// with whatever it declares about itself, the break is on the wire, and the source bytes are
/// untouched. The visible consequence — a field name shorter than the form intends — is the
/// honest one.
#[test]
fn an_orphan_widget_is_declared_rather_than_repaired() {
    let path = engine_fx("form-orphan-widget");
    let before = std::fs::read(&path).expect("fixture readable");

    let a = extract_ok(path.clone());

    assert!(
        codes_of(&a).contains(&ethos_parser_core::codes::FORM_FIELD_PARENT_UNRESOLVED),
        "the broken link must be declared: {:?}",
        codes_of(&a)
    );

    // The widget is still a node, with what it declares about itself.
    let fields: Vec<_> = a
        .pages
        .iter()
        .flat_map(|p| p.objects.iter())
        .filter(|o| {
            matches!(
                o.attributes,
                ethos_parser_core::NodeAttributes::FormField(_)
            )
        })
        .collect();
    assert_eq!(fields.len(), 1, "an orphan is emitted, never skipped");
    assert_eq!(fields[0].text, "Orphaned value");

    // And the file on disk is byte-identical: no in-memory repair reached it.
    assert_eq!(
        std::fs::read(&path).expect("fixture still readable"),
        before,
        "the source bytes must be untouched"
    );
}

/// **XFA is detected and declared, never parsed.**
///
/// The static AcroForm sibling still reads — which is why this is a limitation rather than a
/// refusal — but a sparse field set on a dynamic form must not read as "this form is blank".
#[test]
fn an_xfa_packet_is_declared_and_its_static_sibling_still_reads() {
    let a = extract_ok(engine_fx("form-xfa-stub"));

    assert!(
        codes_of(&a).contains(&ethos_parser_core::codes::XFA_FORMS_NOT_EXTRACTED),
        "{:?}",
        codes_of(&a)
    );
    assert!(
        object_texts(&a).contains(&"Static AcroForm value".to_string()),
        "a static field beside an XFA packet still reads"
    );
    // Nothing tried to read the XML.
    for r in runs(&a) {
        assert!(
            !r.text.contains("xdp"),
            "the packet is not parsed: {:?}",
            r.text
        );
    }
}

fn codes_of(a: &ExtractArtifact) -> Vec<&str> {
    a.assurance
        .limitations
        .iter()
        .map(|l| l.code.as_str())
        .collect()
}

/// **A form's widgets do not become an alignment lattice.**
///
/// v1-S2's detector clusters **run origins**, and a form field is not a run — so 199 widgets on
/// `irs-form-1040-2025` never enter the clustering at all. That is structural exclusion rather
/// than a threshold that happens to reject them, which is the stronger guarantee, and this pins
/// both the mechanism and the outcome.
#[test]
fn form_fields_never_feed_the_table_detectors() {
    let a = extract_ok(path_in("benchmark", "irs-form-1040-2025.pdf"));

    let fields: usize = a
        .pages
        .iter()
        .map(|p| {
            p.objects
                .iter()
                .filter(|o| {
                    matches!(
                        o.attributes,
                        ethos_parser_core::NodeAttributes::FormField(_)
                    )
                })
                .count()
        })
        .sum();
    assert!(
        fields > 100,
        "this form really does carry widgets: {fields}"
    );

    assert_eq!(
        a.pages.iter().map(|p| p.tables.len()).sum::<usize>(),
        0,
        "a form's widgets are not a table, and reading them must not make one appear"
    );

    // A blank text field reports `Absent`, never an empty string: "left unfilled" and "filled in
    // with nothing" are different facts about a form.
    let blank = a
        .pages
        .iter()
        .flat_map(|p| p.objects.iter())
        .filter(|o| match &o.attributes {
            ethos_parser_core::NodeAttributes::FormField(f) => {
                f.value == ethos_parser_core::FieldValue::Absent
            }
            _ => false,
        })
        .count();
    assert!(blank > 0, "this form is blank, and says so per field");

    // Its fully-qualified names really are joined from the `/T` path.
    let named = a
        .pages
        .iter()
        .flat_map(|p| p.objects.iter())
        .filter_map(|o| match &o.attributes {
            ethos_parser_core::NodeAttributes::FormField(f) => f.field_name.clone(),
            _ => None,
        })
        .find(|n| n.contains('.'))
        .expect("a hierarchical field name");
    assert!(named.contains('.'), "{named}");
}

/// **Earlier slices are untouched by reading forms.**
#[test]
fn reading_forms_changes_no_earlier_slices_answer() {
    // S2's golden.
    let golden = extract_ok(conformance("synthetic/table-regular-grid/document.pdf"));
    let t: Vec<_> = golden.pages.iter().flat_map(|p| p.tables.iter()).collect();
    assert_eq!(t.len(), 1);
    assert_eq!((t[0].rows, t[0].columns), (3, 2));
    assert_eq!(t[0].rule, ethos_parser_core::TABLE_DETECTION_UNRULED_V1);

    // S1's golden.
    let ruled = extract_ok(engine_fx("ruled-table-grid"));
    let rt: Vec<_> = ruled.pages.iter().flat_map(|p| p.tables.iter()).collect();
    assert_eq!(rt.len(), 1);
    assert_eq!(rt[0].rule, ethos_parser_core::TABLE_DETECTION_V14);

    // S3's four locator states, still four.
    let tagged = extract_ok(engine_fx("tagged-structure-roles"));
    assert_eq!(runs(&tagged).len(), 5);
    assert!(runs(&tagged).iter().any(|r| matches!(
        r.structural,
        Some(ethos_parser_core::StructuralLocator::PdfArtifact(_))
    )));

    // two-columns: column-major since v1-S5, still no table. Widgets are not runs, so nothing
    // the form walk found could have joined the text order — the four strings here are the four
    // the content stream drew.
    let two = extract_ok(conformance("synthetic/two-columns/document.pdf"));
    let texts: Vec<&str> = runs(&two).iter().map(|r| r.text.as_str()).collect();
    assert_eq!(
        texts,
        vec!["Left top", "Left bottom", "Right top", "Right bottom"]
    );
    assert_eq!(
        two.reading_order_rule,
        ethos_parser_core::READING_ORDER_RULE_V5
    );
    assert!(two.pages.iter().all(|p| p.tables.is_empty()));
}

// -------------------------------------------------------------------------------------------
// 15. Images, findings and the overlay (v1-S6)
// -------------------------------------------------------------------------------------------

/// **A page's `/Resources` inherited from `/Pages` is read as its own would be** (review
/// 2026-09-26). The key is inheritable (PDF 32000-1 Table 30); the tag writer inherited it,
/// and the fonts, the images and classify's image count read the page's own alone — so
/// `image-xobject-drawn` with its dictionary moved up one level was refused for a missing font,
/// where Ghostscript draws it.
#[test]
fn resources_inherited_from_the_page_tree_are_read_as_the_pages_own() {
    let original = std::fs::read(engine_fx("image-xobject-drawn")).expect("fixture readable");
    let mut doc = lopdf::Document::load_mem(&original).expect("lopdf loads");
    let page = doc.get_pages()[&1];
    let page_dict = doc
        .get_object_mut(page)
        .and_then(lopdf::Object::as_dict_mut)
        .expect("the page");
    let resources = page_dict
        .remove(b"Resources")
        .expect("the page's own /Resources");
    let parent = page_dict
        .get(b"Parent")
        .and_then(lopdf::Object::as_reference)
        .expect("a /Parent");
    doc.get_object_mut(parent)
        .and_then(lopdf::Object::as_dict_mut)
        .expect("the /Pages node")
        .set("Resources", resources);
    let inherited = saved(doc);

    let profile = Profile::default();
    let read = |bytes: &[u8]| {
        let doc = Document::open_bytes(bytes, &profile).expect("opens");
        let a = ethos_parser_pdf::extract(&doc, &profile).expect("reads");
        let c = ethos_parser_pdf::classify(&doc, &profile).expect("classifies");
        (
            serde_json::to_value(&a.pages).expect("serializes"),
            serde_json::to_value(&c.pages).expect("serializes"),
        )
    };
    let (pages, classified) = read(&inherited);
    let (their_pages, their_classified) = read(&original);
    assert_eq!(
        pages, their_pages,
        "the runs and the image node, as the page's own resources give them"
    );
    assert_eq!(
        classified, their_classified,
        "and classify counts the image the page inherits"
    );
}

/// **An operator given more operands than Table A.1 gives it is refused** (review 2026-09-26).
/// The interpreter reads operands from the front and a renderer pops them from the back:
/// with eight before `Tm`, the review's `j2_number_split.pdf` placed its text at (7, 2), where
/// neither Ghostscript nor CoreGraphics draws it. Every operator whose operands are read is held
/// to its count: read at exactly it, refused one past it.
#[test]
fn an_operator_given_more_operands_than_table_a1_gives_it_is_refused() {
    // (operator, its operands, one more, what follows so the page stays well-formed)
    let cases = [
        ("cm", "1 0 0 1 0 0", "9 1 0 0 1 0 0", ""),
        ("Tm", "1 0 0 1 72 40", "9 1 0 0 1 72 40", ""),
        ("Tc", "1", "9 1", ""),
        ("Tw", "1", "9 1", ""),
        ("Tz", "100", "9 100", ""),
        ("TL", "12", "9 12", ""),
        ("Tr", "0", "9 0", ""),
        ("Ts", "0", "9 0", ""),
        ("Tf", "/F1 12", "9 /F1 12", ""),
        ("Td", "10 10", "9 10 10", ""),
        ("TD", "10 -12", "9 10 -12", ""),
        ("Tj", "(x)", "(w) (x)", ""),
        ("TJ", "[(x)]", "[(w)] [(x)]", ""),
        ("'", "(x)", "(w) (x)", ""),
        ("\"", "1 2 (x)", "9 1 2 (x)", ""),
        ("BDC", "/P <<>>", "/Q /P <<>>", " EMC"),
        ("BMC", "/P", "/Q /P", " EMC"),
        ("re", "1 2 3 4", "9 1 2 3 4", " n"),
        ("m", "1 2", "9 1 2", " n"),
        ("l", "1 2", "9 1 2", " n"),
        ("Do", "/Absent", "/Other /Absent", ""),
    ];
    for (op, exact, over, after) in cases {
        let page = |operands: &str| {
            with_content(
                format!("BT /F1 12 Tf 12 TL {operands} {op}{after} ET").as_bytes(),
                None,
            )
        };
        extract_bytes(&page(exact)).unwrap_or_else(|e| panic!("`{op}` {exact} is read: {e}"));
        let e = extract_bytes(&page(over)).expect_err(op);
        let n = exact.split(' ').count();
        assert!(
            e.to_string().contains(&format!(
                "`{op}` takes {n} operand(s) in PDF 32000-1 Table A.1 and was given {}",
                n + 1
            )),
            "{op}: {e}"
        );
    }
}

/// **A string ending part-way through a two-byte code is read as Ghostscript renders it, and
/// declared** (review 2026-09-26). Its lone last byte is read as a code of its own: under
/// `composite-font-cid-widths`' Identity-H font `<000102>` reads as `AB`, codes `[1, 2]`, and the
/// pen travels over both. pdf.js reads the byte as a code's first and PDF 32000-1 §9.7.6.3 maps it
/// to `.notdef`, so the reading is counted under `string-ends-mid-code`. The review's sketch,
/// dropping the run, lost 27 runs renderers draw across three real documents.
#[test]
fn a_string_ending_part_way_through_a_code_is_read_as_rendered_and_declared() {
    let read = |content: &[u8]| {
        extract_bytes(&fixture_with_content(
            "composite-font-cid-widths",
            content,
            None,
        ))
        .expect("reads")
    };
    let declared = |a: &ExtractArtifact| {
        a.assurance
            .limitations
            .iter()
            .find(|l| l.code == ethos_parser_core::codes::STRING_ENDS_MID_CODE)
            .map(|l| l.detail.clone())
    };

    let a = read(b"BT /F1 12 Tf 1 0 0 1 40 100 Tm <000102> Tj <0003> Tj ET");
    let kept = runs(&a);
    assert_eq!(
        kept.iter().map(|r| r.text.as_str()).collect::<Vec<_>>(),
        ["AB", "C"]
    );
    // Codes 1 and 2 are 500 and 750 units wide in `/W`: 6 and 9 points at 12 points.
    assert_eq!(
        kept[1].locator.origin_x, 5_500,
        "the pen travelled over both codes"
    );
    let detail = declared(&a).expect("the reading is declared");
    assert!(detail.starts_with("1 text run(s) end part-way"), "{detail}");

    let whole = read(b"BT /F1 12 Tf 1 0 0 1 40 100 Tm <00010002> Tj <0003> Tj ET");
    assert_eq!(declared(&whole), None, "whole codes declare nothing");
}

/// **A field's value and an annotation's text are decoded strictly, and what will not decode is
/// counted** (review 2026-09-26). Both were read as Latin-1, a name lossily: UTF-8 behind its
/// byte-order mark came out as mojibake, and `0xA0`, the euro sign in PDFDocEncoding, as a
/// no-break space. The line controls a multi-line value writes stay text. Since
/// `docs/29-OUTLINES-SCOPE.md` §9 `S-ENC`, `0xA0` and `0x85` read through the derived table, and
/// the refusal is a code that table's three sources part over.
#[test]
fn form_and_annotation_text_is_decoded_strictly_and_counted_where_it_is_not() {
    let undecodable = |a: &ExtractArtifact| {
        a.assurance
            .limitations
            .iter()
            .find(|l| l.code == ethos_parser_core::codes::FORM_ANNOTATION_TEXT_UNDECODABLE)
            .map(|l| l.detail.clone())
    };
    let with_contents = |bytes: &[u8]| {
        let original = std::fs::read(engine_fx("annotation-contents")).expect("fixture readable");
        let mut doc = lopdf::Document::load_mem(&original).expect("lopdf loads");
        annotation_6(&mut doc).set(
            "Contents",
            lopdf::Object::String(bytes.to_vec(), lopdf::StringFormat::Hexadecimal),
        );
        extract_bytes(&saved(doc)).expect("reads")
    };

    let a = with_contents(b"\xef\xbb\xbfCaf\xc3\xa9");
    assert!(
        object_texts(&a).contains(&"Caf\u{e9}".to_string()),
        "{:?}",
        object_texts(&a)
    );
    let a = with_contents(b"one\ttwo\nthree\rfour");
    assert!(object_texts(&a).contains(&"one\ttwo\nthree\rfour".to_string()));
    assert_eq!(undecodable(&a), None, "the line controls are text");

    let a = with_contents(b"Price \xa05 \x85 net");
    assert!(
        object_texts(&a).contains(&"Price \u{20ac}5 \u{2013} net".to_string()),
        "{:?}",
        object_texts(&a)
    );
    assert_eq!(
        undecodable(&a),
        None,
        "the euro sign and the en dash are text"
    );

    let a = with_contents(b"Price \x9f5");
    assert!(!object_texts(&a).iter().any(|t| t.contains("Price")));
    assert_eq!(
        a.pages[0].objects.len(),
        2,
        "the annotation stays, without its text"
    );
    let detail = undecodable(&a).expect("the refusal is counted");
    assert!(detail.starts_with("1 form field value(s)"), "{detail}");

    // A name-valued `/V` that is not UTF-8: the field keeps its node, its value `unsupported`.
    let original = std::fs::read(engine_fx("form-field-value")).expect("fixture readable");
    let mut doc = lopdf::Document::load_mem(&original).expect("lopdf loads");
    let field = doc
        .objects
        .iter()
        .find(|(_, o)| o.as_dict().is_ok_and(|d| d.has(b"V")))
        .map(|(id, _)| *id)
        .expect("a field with a value");
    doc.get_object_mut(field)
        .and_then(lopdf::Object::as_dict_mut)
        .expect("the field")
        .set("V", lopdf::Object::Name(b"Yes\xff".to_vec()));
    let a = extract_bytes(&saved(doc)).expect("reads");
    let values: Vec<_> = a
        .pages
        .iter()
        .flat_map(|p| &p.objects)
        .filter_map(|o| match &o.attributes {
            ethos_parser_core::NodeAttributes::FormField(f) => Some(f.value.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(values, [ethos_parser_core::FieldValue::Unsupported]);
    assert!(undecodable(&a).is_some(), "and counted");
}

/// **A bold line at the head of its text is a label** (`type-size-v5`, decision #47), end to end:
/// set tight over the lines it names, it stands apart from nothing, and the document's limitation
/// counts it as a label. Alone over its paragraph in a document nothing else heads, it is the
/// document's heading (decision #159), level 1, and the Markdown writes it with `#`; where a line
/// ranks, it stays level 7, below every ranked level, a bold line
/// (`labels_heading_recurring_sections_head_a_document_nothing_else_heads`).
#[test]
fn a_bold_label_set_tight_over_its_text_is_a_label() {
    let a = extract_ok(engine_fx("heading-label-line"));
    let headings: Vec<(String, Option<u8>)> = runs(&a)
        .iter()
        .filter(|r| r.inferred_heading)
        .map(|r| (r.text.clone(), r.inferred_heading_level))
        .collect();
    assert_eq!(headings, [("Loan terms".to_string(), None)]);
    let detail = &a
        .assurance
        .limitations
        .iter()
        .find(|l| l.code == ethos_parser_core::codes::HEADINGS_INFERRED_FROM_TYPE)
        .expect("the inference is declared")
        .detail;
    assert!(detail.contains("1 are labels"), "{detail}");
    assert!(
        detail.contains("0 of them are set at least 6/5"),
        "a label is counted once, never also as a sized heading: {detail}"
    );
    let rep = ethos_parser_pdf::to_representation(&a, &Profile::default()).expect("projects");
    let profile = Profile::default();
    let md = ethos_parser_core::to_markdown(
        &rep,
        &profile.parser_version,
        &profile.profile_sha256().unwrap(),
        &profile.markdown_rule,
    )
    .expect("projects")
    .markdown;
    assert!(md.starts_with("# Loan terms\n\n"), "{md}");
}

/// **Where no label's style recurs, the first label heading a paragraph heads the document**
/// (`type-size-v8`, decision #159). A label over a paragraph is level 1; a caption, a label whose
/// text runs on in lower case, and a value over the text after it — the line below farther off
/// than the value is from the label — stay at level 7, and the next label heading a paragraph, set
/// unlike the first, is the one that heads; where two labels recur, none heads alone.
#[test]
fn a_lone_label_over_a_paragraph_heads_a_document_nothing_else_heads() {
    let lines = |y: u32, n: u32, t: &str| -> String {
        (0..n)
            .map(|k| format!("1 0 0 1 72 {} Tm 0 Tr ({t}) Tj ", y - 12 * k))
            .collect()
    };
    let prose = "The fees are paid each month for the work done.";
    let label = |y: u32, t: &str| format!("1 0 0 1 72 {y} Tm 2 Tr ({t}) Tj ");
    let page = |body: String| helvetica_letter_page(&format!("BT 0.3 w /F1 10 Tf {body}ET"));
    let levels = |a: &ExtractArtifact| -> Vec<(String, Option<u8>)> {
        runs(a)
            .iter()
            .filter(|r| r.inferred_heading)
            .map(|r| (r.text.clone(), r.inferred_heading_level))
            .collect()
    };
    let read = |l: &[(&str, Option<u8>)]| -> Vec<(String, Option<u8>)> {
        l.iter().map(|&(t, v)| (t.to_string(), v)).collect()
    };

    let heads = page(label(700, "Scope of work") + &lines(688, 3, prose));
    assert_eq!(levels(&heads), read(&[("Scope of work", None)]));
    let caption = page(label(700, "Figure 2. Fees by month") + &lines(688, 3, prose));
    assert_eq!(
        levels(&caption),
        read(&[("Figure 2. Fees by month", Some(7))])
    );
    // Third review: a caption drawn a word to a run, `Table` and `A.2` apart.
    let split = page(
        label(700, "Table") + "1 0 0 1 104 700 Tm 2 Tr (A.2 Fees) Tj " + &lines(688, 3, prose),
    );
    assert_eq!(
        levels(&split),
        read(&[("Table", Some(7)), ("A.2 Fees", Some(7))])
    );
    let runs_on = page(label(700, "Scope of work") + &lines(688, 3, "is set out in the schedule."));
    assert_eq!(levels(&runs_on), read(&[("Scope of work", Some(7))]));
    let value = page(label(700, "Total") + &lines(688, 1, "1,234.00") + &lines(664, 3, prose));
    assert_eq!(levels(&value), read(&[("Total", Some(7))]));
    // Review: a raised mark on the value's own line is no line below it.
    let raised = page(
        label(700, "Total")
            + &lines(688, 1, "USD 1,234")
            + "1 0 0 1 130 691 Tm 0 Tr (00) Tj "
            + &lines(664, 3, prose),
    );
    assert_eq!(levels(&raised), read(&[("Total", Some(7))]));
    // Nor is a lowered one: a subscript just under the value's baseline, the text far below.
    let lowered = page(
        label(700, "Total")
            + &lines(688, 1, "USD 1,234")
            + "1 0 0 1 130 685 Tm 0 Tr (a) Tj "
            + &lines(664, 3, prose),
    );
    assert_eq!(levels(&lowered), read(&[("Total", Some(7))]));
    // Review: at the foot of a column, the next line in reading order is the next column's top,
    // above the value, and no line below it.
    let column = |x: u32, from: u32, to: u32| -> String {
        (0..)
            .map(|k| from - 12 * k)
            .take_while(|&y| y >= to)
            .map(|y| format!("1 0 0 1 {x} {y} Tm 0 Tr ({prose}) Tj "))
            .collect()
    };
    let foot = page(
        column(72, 700, 544)
            + &label(520, "Total")
            + &lines(508, 1, "1,234.00")
            + &column(330, 700, 508),
    );
    assert_eq!(levels(&foot), read(&[("Total", Some(7))]));
    let second = page(
        label(700, "Total")
            + &lines(688, 1, "1,234.00")
            + &lines(664, 3, prose)
            + "/F1 11 Tf "
            + &label(616, "Terms")
            + "/F1 10 Tf "
            + &lines(604, 3, prose),
    );
    assert_eq!(
        levels(&second),
        read(&[("Total", Some(7)), ("Terms", None)]),
        "the first label heading a paragraph heads, not the first label"
    );
    let recurring = page(
        "/F1 11 Tf ".to_string()
            + &label(700, "Overview")
            + "/F1 10 Tf "
            + &lines(688, 3, prose)
            + &label(640, "Terms")
            + &lines(628, 3, prose)
            + &label(580, "Fees")
            + &lines(568, 3, prose),
    );
    assert_eq!(
        levels(&recurring),
        read(&[("Overview", Some(7)), ("Terms", None), ("Fees", None)]),
        "where sections recur, they head, and no label heads alone"
    );
}

/// **Labels that head recurring sections head a document no line of which ranks**
/// (`type-size-v8`, decision #140). Two labels set alike, each over two lines of text or more, are
/// level 1; a label over one line of value, two labels stacked, a label run in to its text, and
/// two labels set in different sizes stay at level 7 — where no style recurs, the first label
/// heading a paragraph heads the document alone (decision #159,
/// `a_lone_label_over_a_paragraph_heads_a_document_nothing_else_heads`);
/// so does every label where one line is set large, or where a tree is declared. A hanging next
/// line, set right of the label a leading below, is text it heads.
#[test]
fn labels_heading_recurring_sections_head_a_document_nothing_else_heads() {
    let text = |x: u32, y: u32, n: u32| -> String {
        (0..n)
            .map(|k| {
                format!(
                    "1 0 0 1 {x} {} Tm 0 Tr (The fees are paid each month for the work done.) Tj ",
                    y - 12 * k
                )
            })
            .collect()
    };
    let label = |y: u32, t: &str| format!("1 0 0 1 72 {y} Tm 2 Tr ({t}) Tj ");
    let sections = |title: &str, x: u32| {
        format!(
            "BT 0.3 w {title}/F1 10 Tf {}{}{}{}{}{}{}{}{}ET",
            label(700, "Scope of work"),
            text(x, 688, 1) + &text(72, 676, 2),
            label(652, "Fees and costs"),
            text(x, 640, 1) + &text(72, 628, 2),
            label(604, "Contact"),
            text(72, 592, 1),
            label(580, "Article 4"),
            label(568, "Payment terms"),
            text(72, 556, 4),
        )
    };
    let levels = |a: &ExtractArtifact| -> Vec<(String, Option<u8>)> {
        runs(a)
            .iter()
            .filter(|r| r.inferred_heading)
            .map(|r| (r.text.clone(), r.inferred_heading_level))
            .collect()
    };
    let read = |l: [Option<u8>; 5]| -> Vec<(String, Option<u8>)> {
        [
            "Scope of work",
            "Fees and costs",
            "Contact",
            "Article 4",
            "Payment terms",
        ]
        .into_iter()
        .map(String::from)
        .zip(l)
        .collect()
    };
    let headed = read([None, None, Some(7), Some(7), Some(7)]);
    assert_eq!(levels(&helvetica_letter_page(&sections("", 72))), headed);
    assert_eq!(
        levels(&helvetica_letter_page(&sections("", 150))),
        headed,
        "a hanging next line is text the label heads"
    );
    let unlike = sections("", 72).replace(
        "1 0 0 1 72 652 Tm 2 Tr (Fees and costs) Tj ",
        "/F1 11 Tf 1 0 0 1 72 652 Tm 2 Tr (Fees and costs) Tj /F1 10 Tf ",
    );
    assert_eq!(
        levels(&helvetica_letter_page(&unlike)),
        read([None, Some(7), Some(7), Some(7), Some(7)]),
        "two labels set unlike are no recurring sections; the first heads the document alone"
    );
    let ranked = levels(&helvetica_letter_page(&sections(
        "/F1 20 Tf 1 0 0 1 72 740 Tm 0 Tr (Service agreement) Tj ",
        72,
    )));
    assert_eq!(ranked[0], ("Service agreement".to_string(), None));
    assert_eq!(ranked[1..], read([Some(7); 5])[..], "{ranked:?}");

    // Run in: each label's text goes on along its line, a little off its baseline.
    let run_in = helvetica_letter_page(&format!(
        "BT 0.3 w /F1 10 Tf {}1 0 0 1 150 699.6 Tm 0 Tr (is set out below.) Tj {}\
         {}1 0 0 1 150 651.6 Tm 0 Tr (are set out below.) Tj {}ET",
        label(700, "Scope of work"),
        text(72, 688, 3),
        label(652, "Fees and costs"),
        text(72, 640, 3),
    ));
    assert_eq!(
        levels(&run_in),
        read([Some(7), Some(7), None, None, None])[..2]
    );

    // A tree that tags no heading: the same two sections stay labels.
    let mut content = String::new();
    for (k, (t, y)) in [("Scope of work", 700), ("Fees and costs", 644)]
        .into_iter()
        .enumerate()
    {
        content.push_str(&format!(
            "/P << /MCID {} >> BDC BT /F2 12 Tf 72 {y} Td ({t}) Tj ET EMC\n",
            2 * k
        ));
        content.push_str(&format!(
            "/P << /MCID {} >> BDC BT /F1 12 Tf 72 {} Td (The fees are paid each month.) Tj \
             0 -14 Td (The fees are paid each month.) Tj 0 -14 Td (The fees are paid each \
             month.) Tj ET EMC\n",
            2 * k + 1,
            y - 14
        ));
    }
    let tagged = pdf_from_objects(&[
        b"<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 6 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 5 0 R \
           /F2 9 0 R >> >> /Contents 4 0 R >>"
            .to_vec(),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        )
        .into_bytes(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
        b"<< /Type /StructTreeRoot /K [7 0 R 8 0 R] >>".to_vec(),
        b"<< /Type /StructElem /S /P /P 6 0 R /Pg 3 0 R /K [0 2] >>".to_vec(),
        b"<< /Type /StructElem /S /P /P 6 0 R /Pg 3 0 R /K [1 3] >>".to_vec(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold >>".to_vec(),
    ]);
    assert_eq!(
        levels(&extracted(&tagged).expect("reads")),
        read([Some(7), Some(7), None, None, None])[..2]
    );
}

/// **A structure-tree reference to an object the file does not hold is null, and counted**
/// (ParseBench-2 `complex_header_094`). An element at cross-reference offset 0 refused the whole
/// document, while `/Contents` already read such an object as the null PDF 32000-1 §7.3.10 makes
/// it. One at offset 0 and one past the table's end are read as null; the element the file does
/// hold still gives its run a role path, and the run the missing one would have claimed is read.
#[test]
fn a_structure_reference_to_an_object_not_in_use_is_null_and_counted() {
    let content = "/P << /MCID 0 >> BDC BT /F1 12 Tf 72 700 Td (Held) Tj ET EMC\n\
                   /P << /MCID 1 >> BDC BT /F1 12 Tf 72 680 Td (Orphan) Tj ET EMC";
    let bytes = pdf_from_objects(&[
        b"<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 6 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 5 0 R \
           >> >> /Contents 4 0 R >>"
            .to_vec(),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        )
        .into_bytes(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
        b"<< /Type /StructTreeRoot /K [7 0 R 8 0 R 99 0 R] >>".to_vec(),
        b"<< /Type /StructElem /S /P /P 6 0 R /Pg 3 0 R /K 0 >>".to_vec(),
        b"<< /Type /StructElem /S /P /P 6 0 R /Pg 3 0 R /K 1 >>".to_vec(),
    ]);
    // Object 8's row, the eighth after the free head, rewritten to offset 0: listed, not held.
    let head = b"0000000000 65535 f \n";
    let rows = bytes
        .windows(head.len())
        .position(|w| w == head)
        .expect("the table")
        + head.len();
    let row = rows + 7 * 20;
    let mut bytes = bytes;
    bytes[row..row + 20].copy_from_slice(b"0000000000 00000 n \n");

    let a = extracted(&bytes).expect("a reference to no object is null, and the rest is read");
    let held = runs(&a)
        .into_iter()
        .map(|r| {
            let path = match &r.structural {
                Some(ethos_parser_core::StructuralLocator::PdfTagged(t)) => t.role_path.clone(),
                _ => Vec::new(),
            };
            (r.text.as_str(), path)
        })
        .collect::<Vec<_>>();
    assert_eq!(
        held,
        [("Held", vec!["P".to_string()]), ("Orphan", Vec::new())]
    );
    let counted = a
        .assurance
        .limitations
        .iter()
        .find(|l| l.code == ethos_parser_core::codes::STRUCTURE_REFERENCE_UNDEFINED)
        .expect("the null references are declared");
    assert!(
        counted.detail.starts_with("2 reference(s)"),
        "{}",
        counted.detail
    );
    assert!(a
        .assurance
        .limitations
        .iter()
        .any(|l| l.code == ethos_parser_core::codes::STRUCTURE_MCID_UNBOUND));
}

/// **Heading runs a tree cites stay as its elements put them** (decision #141). The projections
/// join heading runs across marked-content sequences no tree cites by the unit clauses an untagged
/// page's take; a tree that tags no heading, so the heading rule reads its type, but cites a
/// heading's number and its title as two elements keeps them two lines, as before.
#[test]
fn heading_runs_a_tree_cites_are_not_joined_across_its_elements() {
    let mut content = String::from(
        "/P << /MCID 0 >> BDC BT /F1 16 Tf 72 700 Td (1.) Tj ET EMC\n\
         /P << /MCID 1 >> BDC BT /F1 16 Tf 95 700 Td (Quarterly) Tj ET EMC\n\
         /P << /MCID 2 >> BDC BT /F1 12 Tf 72 670 Td",
    );
    for _ in 0..5 {
        content.push_str(" (The fees are paid each month for the work done.) Tj 0 -14 Td");
    }
    content.push_str(" ET EMC\n");
    let pdf = pdf_from_objects(&[
        b"<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 6 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 5 0 R \
           >> >> /Contents 4 0 R >>"
            .to_vec(),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        )
        .into_bytes(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
        b"<< /Type /StructTreeRoot /K [7 0 R 8 0 R 9 0 R] >>".to_vec(),
        b"<< /Type /StructElem /S /P /P 6 0 R /Pg 3 0 R /K 0 >>".to_vec(),
        b"<< /Type /StructElem /S /P /P 6 0 R /Pg 3 0 R /K 1 >>".to_vec(),
        b"<< /Type /StructElem /S /P /P 6 0 R /Pg 3 0 R /K 2 >>".to_vec(),
    ]);
    let a = extracted(&pdf).expect("reads");
    let profile = Profile::default();
    let rep = ethos_parser_pdf::to_representation(&a, &profile).expect("projects");
    let md = ethos_parser_core::to_markdown(
        &rep,
        &profile.parser_version,
        &profile.profile_sha256().unwrap(),
        &profile.markdown_rule,
    )
    .expect("projects")
    .markdown;
    assert!(md.starts_with("# 1.\n\n# Quarterly\n\n"), "{md}");
}

/// **A font program that states its weight is read for it** (`page-observations-v4`), end to end: a
/// TrueType font whose dictionary states no weight embeds a program whose `head` table sets the bold
/// bit, and its run is bold.
#[test]
fn a_font_program_that_states_bold_makes_its_run_bold() {
    let a = extract_ok(engine_fx("font-program-bold"));
    let bold: Vec<(String, bool)> = runs(&a).iter().map(|r| (r.text.clone(), r.bold)).collect();
    assert_eq!(bold, [("Stated bold".to_string(), true)]);
}

/// **Fill then stroke is bold; a stroke alone is not** (`page-observations-v4`): rendering modes 2
/// and 6 draw a glyph thicker, as a writer with no bold face of a font draws one; mode 1 draws its
/// outline.
#[test]
fn fill_then_stroke_is_bold_and_a_stroke_alone_is_not() {
    let a = extract_ok(engine_fx("synthetic-bold-fill-stroke"));
    let bold: Vec<bool> = runs(&a)
        .iter()
        .filter(|r| !r.text.trim().is_empty())
        .map(|r| r.bold)
        .collect();
    assert_eq!(bold, [false, true, false, true]);
}

/// **A line its author broke early ends its unit** (`line-units-v3`), end to end: a heading set on
/// two lines stays one unit though its second line's first word would fit after its first, a
/// paragraph its measure wrapped stays one, and a contents list set without markers, whose entries
/// end short of the widest by less than ten line heights, is cut where the next entry's first word
/// would have fit twice over — before `Cash` and `Tax`, and not before `Notes`.
#[test]
fn a_contents_list_is_cut_where_the_next_entry_would_have_fit() {
    let a = extract_ok(engine_fx("units-contents-list"));
    let units: Vec<(String, Option<u32>)> = runs(&a)
        .iter()
        .map(|r| (r.text.clone(), r.layout_unit))
        .collect();
    assert_eq!(
        units.iter().map(|(_, u)| *u).collect::<Vec<_>>(),
        [
            Some(1),
            Some(1),
            Some(2),
            Some(2),
            Some(2),
            Some(3),
            Some(4),
            Some(5),
            Some(5)
        ],
        "{units:?}"
    );
}

/// One US Letter page drawing `content` in Helvetica at its own widths, WinAnsi-encoded, so `\225`
/// is a bullet.
fn helvetica_letter_page(content: &str) -> ExtractArtifact {
    let objects: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] \
           /Resources << /Font << /F1 5 0 R >> >> /Contents 4 0 R >>"
            .to_vec(),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        )
        .into_bytes(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"
            .to_vec(),
    ];
    let profile = Profile::default();
    let d = Document::open_bytes(&pdf_from_objects(&objects), &profile).expect("opens");
    ethos_parser_pdf::extract(&d, &profile).expect("extracts")
}

/// **A column the reading order read is a column, and a paragraph opens at its indent**
/// (`line-units-v6`), end to end, on pages the reading order does not divide.
///
/// Two columns 7.84 points apart, under the reading order's gutter and under the line's height,
/// share their baselines. Read as rows, each column's lines fell into units across the page; the
/// reading order went back left between the two runs of each baseline, so each column is a unit of
/// its own. And a full line set in, where the next returns, opens a paragraph with no space above it.
#[test]
fn a_narrow_gutter_parts_columns_and_an_indent_opens_a_paragraph() {
    let units = |content: &str| -> Vec<u32> {
        let a = helvetica_letter_page(content);
        let inked: Vec<&TextRun> = runs(&a)
            .into_iter()
            .filter(|r| !r.text.trim().is_empty())
            .collect();
        assert!(
            inked.iter().all(|r| r.region.is_none()),
            "the reading order divides none of these pages"
        );
        inked
            .iter()
            .map(|r| r.layout_unit.expect("every line has a unit"))
            .collect()
    };
    // Thirty `n`s of 12-point Helvetica are 200.16 points wide.
    let line = "n".repeat(30);
    let mut columns = String::from(
        "BT /F1 12 Tf 1 0 0 1 72 740 Tm \
         (A title set across the whole width of the page, over both of its columns) Tj ET\n",
    );
    for x in [72, 280] {
        for y in [700, 686, 672] {
            columns += &format!("BT /F1 12 Tf 1 0 0 1 {x} {y} Tm ({line}) Tj ET\n");
        }
    }
    assert_eq!(units(&columns), [1, 2, 2, 2, 3, 3, 3]);

    let mut paragraphs = String::new();
    for (x, y) in [(72, 700), (72, 686), (92, 672), (72, 658), (72, 644)] {
        paragraphs += &format!("BT /F1 12 Tf 1 0 0 1 {x} {y} Tm ({line}) Tj ET\n");
    }
    assert_eq!(units(&paragraphs), [1, 1, 2, 2, 2]);
}

/// **A line is read where the reading order reads it, and its words where the page set them
/// apart** (`line-units-v5`), end to end, on four pages the reading order does not divide.
///
/// A paragraph whose last two baselines a byline beside it shares, the byline drawn first, is one
/// unit: read where the byline was, it fell in two. Beside a bulleted aside drawn before it, the
/// paragraph is still one unit and each bullet opens an item: read with its baseline's runs, each
/// of its lines opened with the aside's bullet. Bullets set apart by their position, with no
/// space drawn after them, each open an item. And a contents list whose words are set by moving the
/// pen is cut before `Cash`, whose first word fits twice over after the entry above once it is read
/// as a word — read as the whole line, it never fit.
#[test]
fn a_line_is_read_where_the_reading_order_reads_it_and_its_words_where_they_stand() {
    let units = |content: &str| -> Vec<(String, u32)> {
        let a = helvetica_letter_page(content);
        let inked: Vec<&TextRun> = runs(&a)
            .into_iter()
            .filter(|r| !r.text.trim().is_empty())
            .collect();
        assert!(
            inked.iter().all(|r| r.region.is_none()),
            "the reading order divides none of these pages"
        );
        inked
            .iter()
            .map(|r| {
                (
                    r.text.clone(),
                    r.layout_unit.expect("every line has a unit"),
                )
            })
            .collect()
    };
    let of = |units: &[(String, u32)]| units.iter().map(|(_, u)| *u).collect::<Vec<_>>();

    // A title across the whole page leaves no gutter for the reading order to divide it at.
    let byline = units(
        "BT /F1 12 Tf 1 0 0 1 72 740 Tm \
         (A title set across the whole width of the page, over both of its columns) Tj ET\n\
         BT /F1 12 Tf 1 0 0 1 400 686 Tm (BY A WRITER) Tj ET\n\
         BT /F1 12 Tf 1 0 0 1 400 672 Tm (AND ANOTHER) Tj ET\n\
         BT /F1 12 Tf 1 0 0 1 72 700 Tm (The first line of a paragraph set across) Tj ET\n\
         BT /F1 12 Tf 1 0 0 1 72 686 Tm (the measure of its column, and its second) Tj ET\n\
         BT /F1 12 Tf 1 0 0 1 72 672 Tm (line, and a third one ending the paragraph.) Tj ET",
    );
    assert_eq!(of(&byline), [1, 2, 2, 3, 3, 3], "{byline:?}");
    let aside = units(
        "BT /F1 12 Tf 1 0 0 1 72 740 Tm \
         (A title set across the whole width of the page, over both of its columns) Tj ET\n\
         BT /F1 12 Tf 1 0 0 1 400 686 Tm (\\225) Tj ET\n\
         BT /F1 12 Tf 1 0 0 1 414 686 Tm (A point aside) Tj ET\n\
         BT /F1 12 Tf 1 0 0 1 400 672 Tm (\\225) Tj ET\n\
         BT /F1 12 Tf 1 0 0 1 414 672 Tm (Another point) Tj ET\n\
         BT /F1 12 Tf 1 0 0 1 72 700 Tm (The first line of a paragraph set across) Tj ET\n\
         BT /F1 12 Tf 1 0 0 1 72 686 Tm (the measure of its column, and its second) Tj ET\n\
         BT /F1 12 Tf 1 0 0 1 72 672 Tm (line, and a third one ending the paragraph.) Tj ET",
    );
    assert_eq!(of(&aside), [1, 2, 2, 3, 3, 4, 4, 4], "{aside:?}");

    let mut list = String::from(
        "BT /F1 12 Tf 1 0 0 1 72 700 Tm (A paragraph line over a list set tight under it.) Tj ET\n",
    );
    for (y, item) in [(686, "First"), (672, "Second"), (658, "Third")] {
        list += &format!(
            "BT /F1 12 Tf 1 0 0 1 72 {y} Tm (\\225) Tj ET\n\
             BT /F1 12 Tf 1 0 0 1 86 {y} Tm ({item} item of the list) Tj ET\n"
        );
    }
    let list = units(&list);
    assert_eq!(of(&list), [1, 2, 2, 3, 3, 4, 4], "{list:?}");

    // Each word drawn on its own, 3 points after the one before it ends, and no space drawn.
    let mut contents = String::new();
    for (y, words) in [
        (
            700,
            [
                (72.0, "Statement"),
                (129.7, "of"),
                (142.71, "comprehensive"),
                (227.07, "income"),
                (268.75, "and"),
                (291.77, "expense"),
            ],
        ),
        (
            686,
            [
                (72.0, "Balance"),
                (118.36, "sheet"),
                (150.71, "and"),
                (173.73, "its"),
                (188.73, "notes"),
                (221.08, "here"),
            ],
        ),
        (
            672,
            [
                (72.0, "Cash"),
                (103.01, "flow"),
                (127.35, "statement"),
                (183.04, "and"),
                (206.06, "related"),
                (245.74, "notes"),
            ],
        ),
    ] {
        for (x, word) in words {
            contents += &format!("BT /F1 12 Tf 1 0 0 1 {x} {y} Tm ({word}) Tj ET\n");
        }
    }
    let contents = units(&contents);
    assert_eq!(
        of(&contents),
        [1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 2, 2, 2, 2, 2, 2],
        "{contents:?}"
    );
}

/// **Small pieces stay with their text** (`line-units-v7`), end to end, on three pages the reading
/// order does not divide. A footnote mark raised against a line's last letter is that line's: it
/// lay past the line's end and was a unit of its own. A list item whose `1.` stands apart from its
/// text, set a line and a half apart, is one unit with its next line at the hanging indent: the
/// marker ended short and was cut, and the next line started too far right of the marker — and so
/// is one whose `1.` is one piece with its text, as Word sets a hanging indent. And a label closed
/// by a colon keeps its value beside it, where the label ended short and was cut, though a label
/// with no value does not take the next label's.
#[test]
fn small_pieces_stay_with_their_text() {
    let units = |content: &str| -> Vec<(String, u32)> {
        let a = helvetica_letter_page(content);
        runs(&a)
            .into_iter()
            .filter(|r| !r.text.trim().is_empty())
            .map(|r| {
                assert!(
                    r.region.is_none(),
                    "the reading order divides none of these"
                );
                (
                    r.text.clone(),
                    r.layout_unit.expect("every line has a unit"),
                )
            })
            .collect()
    };
    let of = |units: &[(String, u32)]| units.iter().map(|(_, u)| *u).collect::<Vec<_>>();

    let mark = units(
        "BT /F1 12 Tf 1 0 0 1 72 700 Tm \
         (The rate of interest was revised in that year under the new notification.) Tj \
         /F1 7 Tf 4 Ts (1) Tj ET\n\
         BT /F1 12 Tf 1 0 0 1 72 686 Tm (All invoices raised after that date carry the new rate.) Tj ET",
    );
    assert_eq!(of(&mark), [1, 1, 1], "{mark:?}");

    // A title across the whole page leaves no gutter for the reading order to divide it at.
    let list = units(
        "BT /F1 12 Tf 1 0 0 1 72 740 Tm \
         (A title set across the whole width of the page, over the list and its markers) Tj ET\n\
         BT /F1 12 Tf 1 0 0 1 72 700 Tm (1.) Tj ET\n\
         BT /F1 12 Tf 1 0 0 1 96 700 Tm \
         (Payment is due within fifteen days of the invoice date. Late payments) Tj ET\n\
         BT /F1 12 Tf 1 0 0 1 96 682 Tm (carry interest at eighteen per cent a year.) Tj ET\n\
         BT /F1 12 Tf 1 0 0 1 72 664 Tm (2.) Tj ET\n\
         BT /F1 12 Tf 1 0 0 1 96 664 Tm (Goods once sold will not be taken back.) Tj ET",
    );
    assert_eq!(of(&list), [1, 2, 2, 2, 3, 3], "{list:?}");
    // Word's own hanging indent: the item's text 18 points right of its `1.`, one piece with it.
    let word = units(
        "BT /F1 12 Tf 1 0 0 1 72 740 Tm \
         (A title set across the whole width of the page, over the list and its markers) Tj ET\n\
         BT /F1 12 Tf 1 0 0 1 72 700 Tm (1.) Tj ET\n\
         BT /F1 12 Tf 1 0 0 1 90 700 Tm \
         (Payment is due within fifteen days of the invoice date. Late payments) Tj ET\n\
         BT /F1 12 Tf 1 0 0 1 90 682 Tm (carry interest at eighteen per cent a year.) Tj ET",
    );
    assert_eq!(of(&word), [1, 2, 2, 2], "{word:?}");

    let labels = units(
        "BT /F1 12 Tf 1 0 0 1 72 700 Tm (Invoice No:) Tj ET\n\
         BT /F1 12 Tf 1 0 0 1 160 700 Tm (ST/26-27/0198) Tj ET\n\
         BT /F1 12 Tf 1 0 0 1 330 700 Tm (Date:) Tj ET\n\
         BT /F1 12 Tf 1 0 0 1 380 700 Tm (13/11/2026) Tj ET",
    );
    assert_eq!(of(&labels), [1, 1, 2, 2], "{labels:?}");
    // A label with no value leads into no other label.
    let empty = units(
        "BT /F1 12 Tf 1 0 0 1 72 700 Tm (Name:) Tj ET\n\
         BT /F1 12 Tf 1 0 0 1 330 700 Tm (Date:) Tj ET\n\
         BT /F1 12 Tf 1 0 0 1 380 700 Tm (13/11/2026) Tj ET",
    );
    assert_eq!(of(&empty), [1, 2, 2], "{empty:?}");
}

/// **A line set at its page's own leading continues its unit** (decision #103), end to end: 12-point
/// Helvetica on a 20-point pitch leaves more than half a line between its lines' boxes, and the page
/// reads its two paragraphs, the 40-point pitch between them still opening the second. A line set
/// at the leading but opening with a sign, `¤`, opens a unit of its own, and so does one opening
/// with a lone `o` set apart from its item, as a symbol font's bullet reads — the item then cut
/// from it, as a label set apart from its value is.
#[test]
fn lines_set_at_their_page_s_leading_are_read_as_their_paragraphs() {
    let mut content = [
        (
            700,
            "The first line of a paragraph set on a pitch wider than usual",
        ),
        (
            680,
            "runs on to a second line set at the same pitch as the first one",
        ),
        (
            660,
            "and to a third line set at that pitch, which ends the paragraph.",
        ),
        (
            620,
            "The second paragraph is set forty points below the one before it",
        ),
        (
            600,
            "and runs on at the pitch of the first paragraph, line under line",
        ),
        (
            580,
            "to a last line set at that same pitch, which ends the paragraph.",
        ),
        (
            560,
            "\\244 An aside opening with a sign is set at the same pitch too.",
        ),
    ]
    .iter()
    .map(|(y, text)| format!("BT /F1 12 Tf 1 0 0 1 72 {y} Tm ({text}) Tj ET\n"))
    .collect::<String>();
    content += "BT /F1 12 Tf 1 0 0 1 72 540 Tm (o) Tj ET\n\
                BT /F1 12 Tf 1 0 0 1 100 540 Tm (An item drawn after a glyph set apart from it.) Tj ET";
    let a = helvetica_letter_page(&content);
    let units: Vec<(String, Option<u32>)> = runs(&a)
        .iter()
        .filter(|r| !r.text.trim().is_empty())
        .map(|r| (r.text.clone(), r.layout_unit))
        .collect();
    assert_eq!(
        units.iter().map(|(_, u)| *u).collect::<Vec<_>>(),
        [1, 1, 1, 2, 2, 2, 3, 4, 5].map(Some),
        "{units:?}"
    );
}

/// **The `images` proof, both halves** (v1-S6).
///
/// A page that PAINTS an image yields a node carrying where it was drawn and which bytes it is.
/// A page that merely declares the same image in its resources and never draws it yields none —
/// because `Do` is what makes a placement, and a resource nobody painted is a resource.
///
/// The two fixtures are the same image object in the same dictionary, so the only difference
/// between them is the `Do`. That is what makes the pair a proof rather than two observations.
#[test]
fn an_image_is_a_node_with_a_placement_and_a_digest() {
    let a = extract_ok(engine_fx("image-xobject-drawn"));
    assert!(a.assurance.capabilities.images);

    let images: Vec<_> = a.pages.iter().flat_map(|p| p.images.iter()).collect();
    assert_eq!(images.len(), 1, "one `Do`, one node");
    let img = images[0];

    // The digest covers the stream AS STORED. Recomputed here from the file's own bytes rather
    // than trusted: an image node's whole claim is "these bytes", and a test that only checked
    // the field was well-formed would pass on a digest of the wrong thing.
    let raw = std::fs::read(engine_fx("image-xobject-drawn")).expect("fixture readable");
    let start = find(&raw, b"stream\n", find(&raw, b"/Subtype /Image", 0)) + b"stream\n".len();
    let end = find(&raw, b"\nendstream", start);
    let expected = ethos_parser_core::Sha256Hex::of_bytes(&raw[start..end]);
    assert_eq!(
        img.attributes.stream_sha256, expected,
        "the digest must be over the encoded stream the file actually holds"
    );
    assert_eq!(img.attributes.stream_bytes, (end - start) as u64);

    // `/FlateDecode` samples are not a file. Claiming `image/png` because the bytes are deflated
    // would send a consumer to open something as a format it is not.
    assert_eq!(img.attributes.filters, vec!["FlateDecode".to_string()]);
    assert_eq!(
        img.attributes.media_type,
        ethos_parser_core::ImageMediaType::PdfEncodedSamples
    );

    // **The placement is the matrix, not the pixel count.** The fixture's image is 2x2 samples
    // and its `cm` paints it into 120x60 points at (40, 60). Those numbers must not be confusable.
    assert_eq!(img.attributes.pixel_width, Some(2));
    assert_eq!(img.attributes.pixel_height, Some(2));
    let rect = img
        .locator
        .rect
        .painted()
        .expect("an axis-aligned `cm` produces a rectangle");
    assert_eq!(
        (rect.x0(), rect.y0(), rect.x1(), rect.y1()),
        (4_000, 8_000, 16_000, 14_000),
        "120x60 points at (40,60) in a 200-point-tall page, in the declared top-left system"
    );
    assert!(
        rect.x1() - rect.x0() != i64::from(img.attributes.pixel_width.unwrap()),
        "the painted width and the sample count must not be the same number, or this fixture \
         cannot tell the two apart"
    );

    // Not a run, and not text. An image node carries no text at all — a description would be a
    // model's opinion and reading pixels would be OCR, and neither is evidence (checklist O20).
    let rep = ethos_parser_pdf::to_representation(&a, &Profile::default()).expect("projects");
    let image_nodes: Vec<_> = rep
        .payload()
        .nodes
        .iter()
        .filter(|n| n.kind == ethos_parser_core::NodeKind::Image)
        .collect();
    assert_eq!(image_nodes.len(), 1);
    assert!(
        image_nodes[0].text.is_empty(),
        "an image node carries no text"
    );
    assert!(matches!(
        image_nodes[0].native_locator,
        ethos_parser_core::NativeLocator::PdfImage(_)
    ));
    assert!(
        !runs(&a).iter().any(|r| r.text.contains("Im1")),
        "an image's resource name is not text and must never appear as one"
    );

    // Half two: the SAME image, declared and never drawn.
    let none = extract_ok(engine_fx("image-declared-not-drawn"));
    assert!(
        none.assurance.capabilities.images,
        "the capability is a property of the profile, not of the document"
    );
    assert_eq!(
        none.pages.iter().map(|p| p.images.len()).sum::<usize>(),
        0,
        "a resource nobody painted is a resource; `Do` is what makes a placement"
    );
}

/// **A form XObject the page draws is read as the page draws it** (`docs/30-FORM-XOBJECTS-SCOPE.md`).
///
/// Through 0.63.0 this fixture's form was counted and not read: its sentence was absent, and
/// `form-xobjects-not-descended` said so on the document and on the page (v2.2-S2). The form draws
/// through the same font object as the page, under a `cm` the page sets, so what is tested is where
/// its text lands, what its font is named by, and that nothing still says it went unread.
#[test]
fn a_drawn_form_xobject_is_read_as_the_page_draws_it() {
    let a = extract_ok(engine_fx("form-xobject-text-drawn"));

    // The form's `1 0 0 1 0 6 Tm` under the page's `1 0 0 1 40 40 cm` is (40, 46) in user space,
    // and 98 points down a 144-point page.
    let placed: Vec<(&str, i64, i64, &str)> = runs(&a)
        .iter()
        .map(|r| {
            let l = &r.locator;
            (r.text.as_str(), l.origin_x, l.origin_y, r.font_id.as_str())
        })
        .collect();
    assert_eq!(
        placed,
        vec![
            ("Drawn by the page", 4000, 4400, "F1"),
            ("Drawn inside the form", 4000, 9800, "Xf1/F1"),
        ],
        "the form's run is named by the resource path that reaches its font, because `/F1` in \
         the page's resources is a different dictionary entry, even where it names the same font"
    );
    assert_eq!(
        a.pages.iter().map(|p| p.images.len()).sum::<usize>(),
        0,
        "a `/Form` is not a picture"
    );
    assert!(
        !a.assurance
            .limitations
            .iter()
            .any(|l| l.code == ethos_parser_core::codes::FORM_XOBJECTS_NOT_DESCENDED),
        "every form here was entered, so nothing may say one was not"
    );
    assert_eq!(
        a.assurance.page_binding_status(1),
        ethos_parser_core::PageBindingResult::Ok,
        "a search over page 1 now observes the form's text too"
    );
    assert!(
        a.assurance.limitations.iter().any(|l| l.code
            == ethos_parser_pdf::limitations::FORM_XOBJECT_TEXT_NOT_DESCENDED
            && l.scope == ethos_parser_core::LimitationScope::Profile),
        "the profile still says which forms descent does not reach"
    );
}

/// **A content stream of nothing but comments draws nothing, and the page is read** (ParseBench
/// `text_ocr__File0021`). Canon scanners write `% CANON_PFINF_TYPE0_TEXTON` as a page's first
/// stream; `lopdf` takes a comment only where the next token follows its line break, so joined to
/// the next stream the comment made it drop the rest of the page, and the page was refused.
#[test]
fn a_stream_of_only_comments_draws_nothing_and_the_page_is_read() {
    let stream = |data: &[u8]| {
        [
            format!("<< /Length {} >>\nstream\n", data.len()).as_bytes(),
            data,
            b"\nendstream",
        ]
        .concat()
    };
    let bytes = pdf_from_objects(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 144] /Resources << /Font << /F1 4 0 R >> \
           >> /Contents [5 0 R 6 0 R] >>"
            .to_vec(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
        stream(b"% CANON_PFINF_TYPE0_TEXTON\n"),
        stream(b"BT /F1 12 Tf 10 100 Td (Scanned) Tj ET"),
    ]);
    let a = extracted(&bytes).expect("the comment draws nothing, and the rest is read");
    assert_eq!(
        runs(&a).iter().map(|r| r.text.as_str()).collect::<Vec<_>>(),
        ["Scanned"]
    );
}

/// **A comment followed by more white space than its line end is white space, and the page is
/// read** (ParseBench-2 `case-0184`). `lopdf` 0.44.0 reads one line end after a comment and then
/// requires a token, so a second line end — the stream's own before the `\n` that joins it to the
/// next, or two inside one stream — or an indented line stopped its decoder, and the page was
/// refused. A `%` inside a string is not a comment and stays in the text.
#[test]
fn a_comment_followed_by_more_white_space_reads_as_white_space() {
    let stream = |data: &[u8]| {
        [
            format!("<< /Length {} >>\nstream\n", data.len()).as_bytes(),
            data,
            b"\nendstream",
        ]
        .concat()
    };
    let page = |contents: &str| {
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 144] /Resources << /Font << /F1 5 0 \
             R >> >> /Contents {contents} >>"
        )
        .into_bytes()
    };
    let bytes = pdf_from_objects(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".to_vec(),
        page("[6 0 R 7 0 R]"),
        page("8 0 R"),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
        stream(b"q %wrap\n"),
        stream(b"BT /F1 12 Tf 10 100 Td (Joined) Tj ET\nQ"),
        stream(b"q %wrap\n\nBT /F1 12 Tf 10 100 Td (50% off) Tj ET %indent\n   Q %end\n\n"),
    ]);
    let a = extracted(&bytes).expect("each comment is white space, and both pages are read");
    let texts = |page: u32| {
        runs(&a)
            .iter()
            .filter(|r| r.locator.page == page)
            .map(|r| r.text.as_str())
            .collect::<Vec<_>>()
    };
    assert_eq!(texts(1), ["Joined"]);
    assert_eq!(texts(2), ["50% off"]);
}

/// **A run's font declares bold and italic in its own dictionary** (decision #38): a bold style
/// word in `/BaseFont`, a `/FontWeight` of 600 or more, the ForceBold flag, an italic style word.
/// A plain face, and a weight of 500, declare neither.
#[test]
fn a_runs_font_declares_bold_and_italic() {
    let stream = |data: &[u8]| {
        [
            format!("<< /Length {} >>\nstream\n", data.len()).as_bytes(),
            data,
            b"\nendstream",
        ]
        .concat()
    };
    let font = |base: &str, descriptor: &str| {
        format!("<< /Type /Font /Subtype /Type1 /BaseFont /{base} {descriptor} >>").into_bytes()
    };
    let descriptor = |extra: &str| {
        format!(
            "/FontDescriptor << /Type /FontDescriptor /FontName /X /Flags 32 /Ascent 718 \
             /Descent -207 /ItalicAngle 0 /StemV 80 /FontBBox [0 -200 1000 900] {extra} >>"
        )
    };
    let bytes = pdf_from_objects(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] /Resources << /Font << /F1 5 0 R \
           /F2 6 0 R /F3 7 0 R /F4 8 0 R /F5 9 0 R /F6 10 0 R >> >> /Contents 4 0 R >>"
            .to_vec(),
        stream(
            b"BT /F1 10 Tf 10 180 Td (Plain) Tj ET BT /F2 10 Tf 10 160 Td (Named) Tj ET \
              BT /F3 10 Tf 10 140 Td (Weighted) Tj ET BT /F4 10 Tf 10 120 Td (Forced) Tj ET \
              BT /F5 10 Tf 10 100 Td (Slanted) Tj ET BT /F6 10 Tf 10 80 Td (Medium) Tj ET",
        ),
        font("Helvetica", ""),
        font("ABCDEF+Arial-BoldMT", ""),
        font("Custom", &descriptor("/FontWeight 700")),
        font("Custom", &descriptor("/Flags 262176")),
        font("Times-Italic", ""),
        font("Custom", &descriptor("/FontWeight 500")),
    ]);
    let a = extracted(&bytes).expect("reads");
    let mut styled: Vec<(&str, bool, bool)> = runs(&a)
        .iter()
        .map(|r| (r.text.as_str(), r.bold, r.italic))
        .collect();
    styled.sort();
    assert_eq!(
        styled,
        [
            ("Forced", true, false),
            ("Medium", false, false),
            ("Named", true, false),
            ("Plain", false, false),
            ("Slanted", false, true),
            ("Weighted", true, false),
        ]
    );
}

/// **A run set a weight class heavier than its page's body is bold** (decision #82, folded into
/// `page-observations-v4`): over a body set at `/FontWeight 400`, a line at 500 is bold, and a line
/// at 300, a run whose font states no weight and the body itself are not; on a page whose body is
/// set at 500, the same line is body text.
#[test]
fn a_run_set_heavier_than_its_pages_body_is_bold() {
    let page = |body: &str| {
        let content = "BT /F1 10 Tf 10 180 Td (A body line of running text, one) Tj ET \
                       BT /F1 10 Tf 10 165 Td (A body line of running text, two) Tj ET \
                       BT /F1 10 Tf 10 150 Td (A body line of running text, three) Tj ET \
                       BT /F2 10 Tf 10 120 Td (Medium) Tj ET BT /F3 10 Tf 10 100 Td (Light) Tj ET \
                       BT /F4 10 Tf 10 80 Td (Unstated) Tj ET";
        let font = |weight: &str| {
            format!(
                "<< /Type /Font /Subtype /Type1 /BaseFont /Custom /FontDescriptor << /Type \
                 /FontDescriptor /FontName /X /Flags 32 /Ascent 718 /Descent -207 /ItalicAngle 0 \
                 /StemV 80 /FontBBox [0 -200 1000 900] {weight} >> >>"
            )
            .into_bytes()
        };
        let bytes = pdf_from_objects(&[
            b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] /Resources << /Font << \
               /F1 5 0 R /F2 6 0 R /F3 7 0 R /F4 8 0 R >> >> /Contents 4 0 R >>"
                .to_vec(),
            format!(
                "<< /Length {} >>\nstream\n{content}\nendstream",
                content.len()
            )
            .into_bytes(),
            font(&format!("/FontWeight {body}")),
            font("/FontWeight 500"),
            font("/FontWeight 300"),
            b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
        ]);
        let a = extracted(&bytes).expect("reads");
        let mut bold: Vec<(String, bool)> = runs(&a)
            .iter()
            .filter(|r| !r.text.trim().is_empty())
            .map(|r| (r.text.clone(), r.bold))
            .collect();
        bold.sort();
        bold
    };
    let bold_of = |runs: &[(String, bool)], text: &str| {
        runs.iter()
            .filter(|(t, _)| t.starts_with(text))
            .map(|(_, b)| *b)
            .collect::<Vec<_>>()
    };
    let regular = page("400");
    assert_eq!(bold_of(&regular, "Medium"), [true], "{regular:?}");
    assert_eq!(bold_of(&regular, "Light"), [false], "{regular:?}");
    assert_eq!(bold_of(&regular, "Unstated"), [false], "{regular:?}");
    assert_eq!(
        bold_of(&regular, "A body line"),
        [false, false, false],
        "{regular:?}"
    );
    let medium = page("500");
    assert_eq!(bold_of(&medium, "Medium"), [false], "{medium:?}");
}

/// **A bold line alone in its block is an inferred heading; a bold line inside a paragraph is a
/// label, below every ranked level** (decision #38, `type-size-v3`; decision #47, `type-size-v5`).
/// Plain 10pt prose on a 12pt leading, a bold `Methods` with 30pt of whitespace above and below —
/// wider than 1.6 leadings, so the leading-gap cut gives it a block of its own — and a bold `Bold
/// lead line` set inside the next paragraph's leading.
#[test]
fn a_bold_line_alone_in_its_block_is_a_heading_and_bold_prose_is_not() {
    let mut content = String::new();
    let mut line = |font: &str, y: i32, text: &str| {
        content.push_str(&format!("BT /{font} 10 Tf 20 {y} Td ({text}) Tj ET\n"));
    };
    for (i, y) in (0..8).map(|i| (i, 380 - 12 * i)) {
        line(
            "F1",
            y,
            &format!("Plain body text that runs across the page, line {i}"),
        );
    }
    line("F2", 266, "Methods");
    for (i, y) in (0..8).map(|i| (i, 236 - 12 * i)) {
        if i == 3 {
            line("F2", y, "Bold lead line");
        } else {
            line(
                "F1",
                y,
                &format!("More plain body text across the page, line {i}"),
            );
        }
    }
    let stream = [
        format!("<< /Length {} >>\nstream\n", content.len()).into_bytes(),
        content.into_bytes(),
        b"\nendstream".to_vec(),
    ]
    .concat();
    let bytes = pdf_from_objects(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Resources << /Font << /F1 5 0 R \
           /F2 6 0 R >> >> /Contents 4 0 R >>"
            .to_vec(),
        stream,
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold >>".to_vec(),
    ]);
    let a = extracted(&bytes).expect("reads");
    let headings: Vec<(&str, Option<u8>)> = runs(&a)
        .iter()
        .filter(|r| r.inferred_heading)
        .map(|r| (r.text.as_str(), r.inferred_heading_level))
        .collect();
    // A run records level 1 as no level.
    assert_eq!(headings, [("Methods", None), ("Bold lead line", Some(7))]);
    let lead = runs(&a)
        .into_iter()
        .find(|r| r.text == "Bold lead line")
        .expect("the bold lead line is read");
    assert!(
        lead.bold && lead.block.is_some(),
        "the premise: bold, and inside a block"
    );
}

/// **A line set a weight heavier than its page's text reads as a bold one does** (`type-size-v7`,
/// decision #64): a `Medium` line alone in its block over `Regular` prose is a heading, and one set
/// inside a paragraph a label — and since decision #82 their runs are bold, while the prose and the
/// light caption are not. The text's weight is the class most of the page is set in, not a light
/// caption's; set in it, the same lines are neither.
#[test]
fn a_line_set_heavier_than_its_text_reads_as_a_bold_one() {
    let page = |body_face: &str, heading_face: &str| {
        let mut content = String::new();
        let mut line = |font: &str, y: i32, text: &str| {
            content.push_str(&format!("BT /{font} 10 Tf 20 {y} Td ({text}) Tj ET\n"));
        };
        line("F3", 392, "Caption in a light face");
        for (i, y) in (0..8).map(|i| (i, 380 - 12 * i)) {
            line(
                "F1",
                y,
                &format!("Plain body text that runs across the page, line {i}"),
            );
        }
        line("F2", 266, "Methods");
        for (i, y) in (0..8).map(|i| (i, 236 - 12 * i)) {
            if i == 3 {
                line("F2", y, "Medium lead line");
            } else {
                line(
                    "F1",
                    y,
                    &format!("More plain body text across the page, line {i}"),
                );
            }
        }
        let stream = [
            format!("<< /Length {} >>\nstream\n", content.len()).into_bytes(),
            content.into_bytes(),
            b"\nendstream".to_vec(),
        ]
        .concat();
        let widths: String = std::iter::repeat_n("500", 95).collect::<Vec<_>>().join(" ");
        let font = |name: &str| {
            format!(
                "<< /Type /Font /Subtype /Type1 /BaseFont /{name} /FirstChar 32 /LastChar 126 \
                 /Widths [{widths}] /FontDescriptor << /Type /FontDescriptor /FontName /{name} \
                 /Flags 32 /Ascent 718 /Descent -207 /ItalicAngle 0 /StemV 80 \
                 /FontBBox [0 -200 1000 900] >> >>"
            )
            .into_bytes()
        };
        let bytes = pdf_from_objects(&[
            b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Resources << /Font << \
               /F1 5 0 R /F2 6 0 R /F3 7 0 R >> >> /Contents 4 0 R >>"
                .to_vec(),
            stream,
            font(body_face),
            font(heading_face),
            font("Face-Light"),
        ]);
        extracted(&bytes).expect("reads")
    };
    let headings = |a: &ExtractArtifact| -> Vec<(String, Option<u8>)> {
        runs(a)
            .iter()
            .filter(|r| r.inferred_heading)
            .map(|r| (r.text.clone(), r.inferred_heading_level))
            .collect()
    };
    let heavier = page("Face-Regular", "Face-Medium");
    assert_eq!(
        headings(&heavier),
        [
            ("Methods".to_string(), None),
            ("Medium lead line".to_string(), Some(7))
        ]
    );
    let bold: Vec<&str> = runs(&heavier)
        .iter()
        .filter(|r| r.bold)
        .map(|r| r.text.as_str())
        .collect();
    assert_eq!(
        bold,
        ["Methods", "Medium lead line"],
        "decision #82: the runs set a weight heavier than the text are bold, and only they"
    );
    assert!(
        headings(&page("Face-Regular", "Face-Regular")).is_empty(),
        "the text's own weight, a light caption above it"
    );
}

/// **A numbered bold line set tight over its text is a heading; the same line unnumbered is a
/// label** (decision #38, `type-size-v4`; decision #47, `type-size-v5`). Plain prose on a 12pt
/// leading; 30 points of space; then a bold line and, a leading below it, the prose it heads.
/// Numbered, it needs only the room above. Unnumbered, the limitation counts it a label, and alone
/// over its paragraph in a document nothing else heads, it heads the document (decision #159).
#[test]
fn a_numbered_bold_line_set_tight_over_its_text_is_a_heading() {
    let page = |label: &str| {
        let mut content = String::new();
        let mut line = |font: &str, y: i32, text: &str| {
            content.push_str(&format!("BT /{font} 10 Tf 20 {y} Td ({text}) Tj ET\n"));
        };
        for (i, y) in (0..8).map(|i| (i, 380 - 12 * i)) {
            line(
                "F1",
                y,
                &format!("Plain body text that runs across the page, line {i}"),
            );
        }
        line("F2", 266, label);
        for (i, y) in (0..8).map(|i| (i, 254 - 12 * i)) {
            line(
                "F1",
                y,
                &format!("More plain body text across the page, line {i}"),
            );
        }
        let stream = [
            format!("<< /Length {} >>\nstream\n", content.len()).into_bytes(),
            content.into_bytes(),
            b"\nendstream".to_vec(),
        ]
        .concat();
        pdf_from_objects(&[
            b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Resources << /Font << /F1 5 0 R \
               /F2 6 0 R >> >> /Contents 4 0 R >>"
                .to_vec(),
            stream,
            b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
            b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold >>".to_vec(),
        ])
    };
    let headings = |bytes: &[u8]| -> (Vec<(String, Option<u8>)>, String) {
        let a = extracted(bytes).expect("reads");
        let detail = a
            .assurance
            .limitations
            .iter()
            .find(|l| l.code == ethos_parser_core::codes::HEADINGS_INFERRED_FROM_TYPE)
            .expect("the inference is declared")
            .detail
            .clone();
        let lines = runs(&a)
            .iter()
            .filter(|r| r.inferred_heading)
            .map(|r| (r.text.clone(), r.inferred_heading_level))
            .collect();
        (lines, detail)
    };
    // A run records level 1 as no level.
    let (numbered, detail) = headings(&page("3.1. Methods"));
    assert_eq!(numbered, [("3.1. Methods".to_string(), None)]);
    assert!(detail.contains("0 are labels"), "{detail}");
    // Decision #174: an appendix's number is a section number too, and a roman chapter's.
    let (appendix, detail) = headings(&page("B.1 Methods"));
    assert_eq!(appendix, [("B.1 Methods".to_string(), None)]);
    assert!(detail.contains("0 are labels"), "{detail}");
    let (chapter, detail) = headings(&page("II.1 Methods"));
    assert_eq!(chapter, [("II.1 Methods".to_string(), None)]);
    assert!(detail.contains("0 are labels"), "{detail}");
    // A code of capitals no chapter is numbered with is no number: a label, as `Methods` is.
    let (code, detail) = headings(&page("CM.2.061 Methods"));
    assert_eq!(code, [("CM.2.061 Methods".to_string(), None)]);
    assert!(detail.contains("1 are labels"), "{detail}");
    let (label, detail) = headings(&page("Methods"));
    assert_eq!(label, [("Methods".to_string(), None)]);
    assert!(detail.contains("1 are labels"), "{detail}");
}

/// **A line read right to left opens with the number its reader starts it with** (decision #174,
/// through decision #54's reading). The page above, its bold line now Arabic, drawn as a
/// bidi-resolving producer draws it: its glyphs where they sit, left to right. `١.٢ عنوان` is
/// drawn `ناونع ١.٢`; read, it opens with its number and stands with the room above it alone.
/// `تقرير عام ٢٠٢٤` is drawn opening with its year; read, it opens with none and is a label.
#[test]
fn a_line_read_right_to_left_opens_with_the_number_its_reader_starts_it_with() {
    let page = |drawn: &str| {
        let mut content = String::new();
        for (i, y) in (0..8).map(|i| (i, 380 - 12 * i)) {
            content.push_str(&format!(
                "BT /F1 10 Tf 20 {y} Td (Plain body text that runs across the page, line {i}) Tj \
                 ET\n"
            ));
        }
        content.push_str(&format!("BT /F2 10 Tf 20 266 Td ({drawn}) Tj ET\n"));
        for (i, y) in (0..8).map(|i| (i, 254 - 12 * i)) {
            content.push_str(&format!(
                "BT /F1 10 Tf 20 {y} Td (More plain body text across the page, line {i}) Tj ET\n"
            ));
        }
        let stream = |data: &[u8]| {
            [
                format!("<< /Length {} >>\nstream\n", data.len()).as_bytes(),
                data,
                b"\nendstream",
            ]
            .concat()
        };
        let widths = vec!["556"; 91].join(" ");
        pdf_from_objects(&[
            b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Resources << /Font << /F1 5 0 R \
               /F2 6 0 R >> >> /Contents 4 0 R >>"
                .to_vec(),
            stream(content.as_bytes()),
            b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
            format!(
                "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold /FirstChar 32 \
                 /LastChar 122 /Widths [{widths}] /ToUnicode 7 0 R >>"
            )
            .into_bytes(),
            // `a` to `j` are Arabic letters, `0` to `4` Arabic-Indic digits.
            stream(
                b"begincmap 1 begincodespacerange <00> <FF> endcodespacerange 15 beginbfchar \
                  <20> <0020> <2E> <002E> <30> <0660> <31> <0661> <32> <0662> <34> <0664> \
                  <61> <0639> <62> <0646> <63> <0648> <64> <0627> <66> <062A> <67> <0642> \
                  <68> <0631> <69> <064A> <6A> <0645> endbfchar endcmap",
            ),
        ])
    };
    let read = |drawn: &str| {
        let a = extracted(&page(drawn)).expect("reads");
        let detail = a
            .assurance
            .limitations
            .iter()
            .find(|l| l.code == ethos_parser_core::codes::HEADINGS_INFERRED_FROM_TYPE)
            .expect("the inference is declared")
            .detail
            .clone();
        let reading = runs(&a)
            .iter()
            .find_map(|r| r.reading.as_ref())
            .expect("the Arabic line is read right to left")
            .text
            .clone();
        (reading, detail)
    };
    let (reading, detail) = read("bdcba 1.2");
    assert_eq!(reading, "١.٢ عنوان");
    assert!(detail.contains("0 are labels"), "{detail}");
    let (reading, detail) = read("2024 jda hihgf");
    assert_eq!(reading, "تقرير عام ٢٠٢٤");
    assert!(detail.contains("1 are labels"), "{detail}");
}

/// A one-page document, 300 by 200 points, whose page names Helvetica as `/F1` (object 4) and
/// draws `page` (object 5). Each of `forms` is a form XObject from object 6 on: its extra dictionary
/// entries, and its content.
fn form_document(page_xobjects: &str, page: &[u8], forms: &[(&str, &[u8])]) -> Vec<u8> {
    let stream = |extra: &str, data: &[u8]| {
        [
            format!("<< {extra} /Length {} >>\nstream\n", data.len()).as_bytes(),
            data,
            b"\nendstream",
        ]
        .concat()
    };
    let mut objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] /Resources << /Font << /F1 4 0 \
             R >> /XObject << {page_xobjects} >> >> /Contents 5 0 R >>"
        )
        .into_bytes(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
        stream("", page),
    ];
    for (dict, data) in forms {
        objects.push(stream(
            &format!("/Type /XObject /Subtype /Form /BBox [0 0 300 200] {dict}"),
            data,
        ));
    }
    pdf_from_objects(&objects)
}

/// Every run as (text, origin x, origin y, font id), sorted, so a test reads where text landed and
/// not which order the reading-order cut put it in.
fn placed(a: &ExtractArtifact) -> Vec<(String, i64, i64, String)> {
    let mut out: Vec<_> = runs(a)
        .iter()
        .map(|r| {
            let l = &r.locator;
            (r.text.clone(), l.origin_x, l.origin_y, r.font_id.clone())
        })
        .collect();
    out.sort();
    out
}

fn limitation_detail(a: &ExtractArtifact, code: &str) -> Option<String> {
    a.assurance
        .limitations
        .iter()
        .find(|l| l.code == code && l.scope == ethos_parser_core::LimitationScope::Document)
        .map(|l| l.detail.clone())
}

/// **A form runs under its `/Matrix`, nested forms under both, and each draw shows its text
/// where it draws it** (`docs/30-FORM-XOBJECTS-SCOPE.md` §4). `/Fm1` is drawn twice, 50 points
/// apart, and draws `/Fm2`; four runs, each placed by the page's `cm`, `/Fm1`'s matrix and its own
/// text matrix, each font named by the resource path that reaches it.
#[test]
fn a_form_runs_under_its_matrix_and_each_draw_shows_its_text() {
    let bytes = form_document(
        "/Fm1 6 0 R",
        b"q 1 0 0 1 10 10 cm /Fm1 Do Q q 1 0 0 1 10 60 cm /Fm1 Do Q",
        &[
            (
                "/Matrix [1 0 0 1 5 0] /Resources << /Font << /F1 4 0 R >> /XObject << /Fm2 7 0 R \
                 >> >>",
                b"BT /F1 10 Tf 0 0 Td (One) Tj ET /Fm2 Do",
            ),
            (
                "/Resources << /Font << /F1 4 0 R >> >>",
                b"BT /F1 10 Tf 0 20 Td (Two) Tj ET",
            ),
        ],
    );
    let a = extracted(&bytes).expect("reads");
    let at = |t: &str, y: i64, font: &str| (t.to_string(), 1500, y, font.to_string());
    assert_eq!(
        placed(&a),
        vec![
            at("One", 14000, "Fm1/F1"),
            at("One", 19000, "Fm1/F1"),
            at("Two", 12000, "Fm1/Fm2/F1"),
            at("Two", 17000, "Fm1/Fm2/F1"),
        ]
    );
    assert_eq!(
        limitation_detail(&a, ethos_parser_core::codes::FORM_XOBJECTS_NOT_DESCENDED),
        None
    );
}

/// **A form that draws itself, and one nested past eight, is not entered and is counted** (§7).
/// The first has no finite reading; the second is the bound. The text of every form entered is
/// read, once each.
#[test]
fn a_form_drawing_itself_or_nested_past_eight_is_counted_not_entered() {
    let itself = form_document(
        "/Fm1 6 0 R",
        b"/Fm1 Do",
        &[(
            "/Resources << /Font << /F1 4 0 R >> /XObject << /Fm1 6 0 R >> >>",
            b"BT /F1 10 Tf 20 20 Td (Self) Tj ET /Fm1 Do",
        )],
    );
    let a = extracted(&itself).expect("reads, and ends");
    assert_eq!(
        runs(&a).iter().map(|r| r.text.as_str()).collect::<Vec<_>>(),
        ["Self"]
    );
    let detail = limitation_detail(&a, ethos_parser_core::codes::FORM_XOBJECTS_NOT_DESCENDED)
        .expect("the inner `Do` was not entered, and the document says so");
    assert!(detail.starts_with("1 XObject(s)"), "{detail}");

    // Ten forms, each drawing the next: eight are entered, and the ninth's `Do` is counted.
    let names: Vec<String> = (1..=10).map(|k| format!("/L{k} {} 0 R", 5 + k)).collect();
    let contents: Vec<Vec<u8>> = (1..=10)
        .map(|k| format!("BT /F1 10 Tf 10 {} Td (L{k}) Tj ET /L{} Do", 10 * k, k + 1).into_bytes())
        .collect();
    let dicts: Vec<String> = (1..=10)
        .map(|k| {
            let next = names.get(k).cloned().unwrap_or_default();
            format!("/Resources << /Font << /F1 4 0 R >> /XObject << {next} >> >>")
        })
        .collect();
    let forms: Vec<(&str, &[u8])> = dicts
        .iter()
        .zip(&contents)
        .map(|(d, c)| (d.as_str(), c.as_slice()))
        .collect();
    let deep = form_document(&names[0], b"/L1 Do", &forms);
    let a = extracted(&deep).expect("reads");
    let mut texts: Vec<String> = runs(&a).iter().map(|r| r.text.clone()).collect();
    texts.sort();
    assert_eq!(texts, ["L1", "L2", "L3", "L4", "L5", "L6", "L7", "L8"]);
    let detail = limitation_detail(&a, ethos_parser_core::codes::FORM_XOBJECTS_NOT_DESCENDED)
        .expect("the ninth form was not entered");
    assert!(detail.starts_with("1 XObject(s)"), "{detail}");
}

/// **What a form does to the state stays inside it** (§4). This form selects a font the page does
/// not have, pops two graphics states it never pushed and opens an `/Artifact` it never closes.
/// The page's next run is drawn in the page's own font and is not an artifact; without the
/// restoration it would name a font the page cannot resolve and the page would be refused.
#[test]
fn the_page_state_survives_a_form() {
    let bytes = form_document(
        "/Fm1 6 0 R",
        b"BT /F1 12 Tf ET q /Fm1 Do Q BT 10 80 Td (After) Tj ET",
        &[(
            "/Resources << /Font << /G1 4 0 R >> >>",
            b"BT /G1 8 Tf 10 120 Td (Inside) Tj ET Q Q /Artifact BMC",
        )],
    );
    let a = extracted(&bytes).expect("reads");
    let after = runs(&a)
        .into_iter()
        .find(|r| r.text == "After")
        .expect("the page's run");
    assert_eq!(after.font_id, "F1");
    assert_eq!(after.structural, None, "not inside the form's `/Artifact`");
    let inside = runs(&a)
        .into_iter()
        .find(|r| r.text == "Inside")
        .expect("the form's run");
    assert_eq!(inside.font_id, "Fm1/G1");
}

/// **What a form pops of the page's saved states and open sequences is given back where it ends**
/// (`docs/30-FORM-XOBJECTS-SCOPE.md` §4), however deep it pops and whatever it leaves open. Each
/// form here closes more than it opened, one of them inside the other, and opens more before it
/// ends: the page's runs come out exactly as under a form that draws nothing — their places, fonts
/// and sizes, and the `/Artifact` they are in.
#[test]
fn a_form_gives_back_the_states_and_sequences_it_popped() {
    let page = b"BT /F1 12 Tf ET q 1 0 0 1 20 10 cm /Artifact BMC q BT /F1 7 Tf ET /Span BMC \
        /Fm1 Do BT 10 80 Td (Inside) Tj ET EMC Q BT 10 60 Td (Spanned) Tj ET EMC Q \
        BT 10 40 Td (After) Tj ET";
    let popping = form_document(
        "/Fm1 6 0 R",
        page,
        &[
            (
                "/Resources << /Font << /G1 4 0 R >> /XObject << /Fm2 7 0 R >> >>",
                b"Q EMC 1 0 0 1 30 0 cm BT /G1 9 Tf ET q /P BMC /Fm2 Do Q EMC q /Artifact BMC",
            ),
            (
                "/Resources << /Font << /G1 4 0 R >> >>",
                b"Q Q Q EMC EMC EMC 1 0 0 1 0 50 cm BT /G1 5 Tf ET q /Span BMC",
            ),
        ],
    );
    let empty = form_document("/Fm1 6 0 R", page, &[("", b"")]);
    let read = |bytes: &[u8]| format!("{:?}", runs(&extracted(bytes).expect("reads")));
    assert_eq!(read(&popping), read(&empty));
    let a = extracted(&popping).expect("reads");
    let placed: Vec<_> = runs(&a)
        .iter()
        .map(|r| (r.text.as_str(), r.font_size, r.structural.is_some()))
        .collect();
    assert_eq!(
        placed,
        [
            ("Inside", 700, true),
            ("Spanned", 1200, true),
            ("After", 1200, false)
        ],
        "each run under the state the page itself saved"
    );
}

/// **A layer a form switches on again ends with the form** (decision #139): the page's `/OC`
/// sequence the form closes, and the one it opens in a layer left on, are the page's again after
/// it, so the run inside the page's sequence is still hidden.
#[test]
fn a_form_closing_the_pages_layer_leaves_it_hidden_after() {
    let stream = "/OC /Off BDC /Fm Do BT /F1 10 Tf 1 0 0 1 20 320 Tm (Still hidden) Tj ET EMC \
                  BT /F1 10 Tf 1 0 0 1 20 300 Tm (Shown) Tj ET";
    let read = |form: &str| findings_of(&layered_page("<< /OFF [6 0 R] >>", "", form, stream));
    let empty = read("");
    assert_eq!(read("EMC /OC /Off BDC"), empty);
    assert_eq!(
        empty,
        [
            (
                "Still hidden".to_owned(),
                vec![ethos_parser_core::TextFinding::HiddenLayer]
            ),
            ("Shown".to_owned(), vec![])
        ]
    );
}

/// **A form's `TJ` gaps stay in the form** (ParseBench `annual-report_fy2024_ja_p10`). A gap after
/// a run this reader drops is written onto the last run kept, so two words do not fuse across lost
/// text — but the last run kept in the page's stream is not the form's to write on. That page's
/// `N` came out as `N` and six spaces, the gaps of a form whose glyphs this profile could not name.
#[test]
fn a_forms_tj_gaps_are_never_written_onto_the_pages_runs() {
    let stream = |extra: &str, data: &[u8]| {
        [
            format!("<< {extra} /Length {} >>\nstream\n", data.len()).as_bytes(),
            data,
            b"\nendstream",
        ]
        .concat()
    };
    let bytes = pdf_from_objects(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] /Resources << /Font << /F1 4 0 R >> \
           /XObject << /Fm1 6 0 R >> >> /Contents 5 0 R >>"
            .to_vec(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
        stream("", b"BT /F1 10 Tf 10 100 Td (Page) Tj ET /Fm1 Do"),
        stream(
            "/Type /XObject /Subtype /Form /BBox [0 0 300 200] /Resources << /Font << /G1 7 0 R >> \
             >>",
            b"BT /G1 10 Tf 10 80 Td [(A) -300 (A) -300 (A)] TJ ET",
        ),
        // A font whose `/Differences` names a glyph this profile cannot map: its runs are dropped,
        // and their gaps have no run of the form's to go on.
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding << /Differences \
           [65 /g123] >> >>"
            .to_vec(),
    ]);
    let a = extracted(&bytes).expect("reads");
    assert_eq!(
        runs(&a).iter().map(|r| r.text.as_str()).collect::<Vec<_>>(),
        ["Page"],
        "the page's run is the page's, and the form's dropped glyphs lend it nothing"
    );
}

/// **A form drawn inside one of the page's marked-content sequences takes its id; an id the form
/// opens itself binds nothing** (§7). The form's own id indexes its `/StructParents`, which this
/// reader does not open, so its run carries none, and the document counts the sequence.
#[test]
fn a_form_takes_the_pages_mcid_and_its_own_binds_nothing() {
    let bytes = form_document(
        "/Fm1 6 0 R",
        b"/P << /MCID 0 >> BDC q /Fm1 Do Q EMC",
        &[(
            "/Resources << /Font << /F1 4 0 R >> >>",
            b"BT /F1 10 Tf 10 100 Td (Outer) Tj ET /Span << /MCID 7 >> BDC BT /F1 10 Tf 10 80 Td \
              (Inner) Tj ET EMC",
        )],
    );
    let a = extracted(&bytes).expect("reads");
    let structural = |t: &str| {
        runs(&a)
            .into_iter()
            .find(|r| r.text == t)
            .map(|r| r.structural.clone())
            .expect("the run")
    };
    assert_eq!(
        structural("Outer"),
        Some(ethos_parser_core::StructuralLocator::PdfMcid(0))
    );
    assert_eq!(structural("Inner"), None);
    let detail = limitation_detail(&a, ethos_parser_core::codes::FORM_XOBJECT_MCIDS_NOT_BOUND)
        .expect("the form's own id is counted");
    assert!(
        detail.starts_with("1 marked-content sequence(s)"),
        "{detail}"
    );
}

/// **A form whose stream does not decode refuses the page, as the page's own stream would**
/// (§7): a page read without what it draws is a read nobody made. And a form with no
/// `/Resources` draws with the page's (PDF 32000-1 §7.8.3).
#[test]
fn an_undecodable_form_refuses_the_page_and_a_resourceless_form_uses_the_pages() {
    let broken = form_document(
        "/Fm1 6 0 R",
        b"/Fm1 Do",
        &[(
            "/Filter /FlateDecode /Resources << /Font << /F1 4 0 R >> >>",
            b"not a deflate stream",
        )],
    );
    let e = extracted(&broken).expect_err("refused");
    assert!(e.to_string().contains("page 1, form 6 0 R"), "{e}");

    let borrowed = form_document(
        "/Fm1 6 0 R",
        b"/Fm1 Do",
        &[("", b"BT /F1 10 Tf 10 100 Td (Borrowed) Tj ET")],
    );
    let a = extracted(&borrowed).expect("reads");
    assert_eq!(
        placed(&a)
            .into_iter()
            .map(|(t, .., f)| (t, f))
            .collect::<Vec<_>>(),
        [("Borrowed".to_string(), "Fm1/F1".to_string())]
    );
}

/// A page drawing `page`, whose `/F1` to `/F3` each draw the next form ten times and whose `/F4`
/// draws `leaf`: one page `Do` runs `leaf` a thousand times.
fn form_chain(leaf: &[u8], page: &[u8]) -> Vec<u8> {
    let ten = |next: &str| format!("/{next} Do ").repeat(10).into_bytes();
    let resources = |next: &str, number: u32| {
        format!("/Resources << /Font << /F1 4 0 R >> /XObject << /{next} {number} 0 R >> >>")
    };
    form_document(
        "/F1 6 0 R",
        page,
        &[
            (&resources("F2", 7), &ten("F2")),
            (&resources("F3", 8), &ten("F3")),
            (&resources("F4", 9), &ten("F4")),
            ("/Resources << /Font << /F1 4 0 R >> >>", leaf),
        ],
    )
}

/// **The operations a page runs through its forms count toward its ceiling** (decision #34).
/// Each `/Fk` draws the next ten times, so one page `Do` runs about 111,000 operations: past what
/// a page read in parallel holds, so it is read again alone and reads whole. Twenty draws pass the
/// page ceiling itself, and are refused naming the page.
#[test]
fn forms_count_toward_the_page_operation_ceiling() {
    let leaf = [
        b"BT /F1 10 Tf 10 10 Td (Leaf) Tj ET ".to_vec(),
        b"0 g ".repeat(100),
    ]
    .concat();
    let a = extracted(&form_chain(&leaf, b"/F1 Do")).expect("read again alone, and whole");
    assert_eq!(runs(&a).len(), 1000);

    let twenty = "/F1 Do ".repeat(20);
    let e = extracted(&form_chain(&leaf, twenty.as_bytes())).expect_err("past the ceiling");
    assert!(
        e.to_string().contains("content operations on page 1"),
        "{e}"
    );
}

/// **The operands a form holds count toward the page's ceiling each time it runs** (decision
/// #210). A form is decoded once and may be drawn many times, each run reading its operands again:
/// here a leaf of one `TJ` of 4,000 numbers, drawn a thousand times for each page `Do`, costs an
/// operation for every eight of them each time. Three draws pass the page ceiling, and were read.
#[test]
fn a_forms_operands_count_toward_the_page_ceiling_each_time_it_runs() {
    let leaf = format!("BT /F1 10 Tf 10 10 Td [{}] TJ ET ", "0 ".repeat(4_000)).into_bytes();
    extracted(&form_chain(&leaf, b"/F1 Do")).expect("a thousand runs, within the ceiling");
    let three = "/F1 Do ".repeat(3);
    let e = extracted(&form_chain(&leaf, three.as_bytes())).expect_err("three thousand");
    assert!(
        e.to_string().contains("content operations on page 1"),
        "{e}"
    );

    // The page's own operands leave its forms less. Two draws cost 1,004,220 and are read; beside
    // a `TJ` of 360,000 numbers, which costs the page 45,001, they pass the ceiling, in `extract`
    // and in `classify`.
    let two = b"/F1 Do /F1 Do";
    extracted(&form_chain(&leaf, two)).expect("two thousand runs, within the ceiling");
    let numbers = format!("BT /F1 12 Tf 72 720 Td [{}] TJ ET ", "0 ".repeat(360_000));
    let page = form_chain(&leaf, &[numbers.as_bytes(), two].concat());
    let e = extracted(&page).expect_err("the page's operands leave too little");
    assert!(
        e.to_string().contains("content operations on page 1"),
        "{e}"
    );
    let profile = Profile::default();
    let doc = Document::open_bytes(&page, &profile).expect("opens");
    let e = ethos_parser_pdf::classify(&doc, &profile).expect_err("past the ceiling");
    assert!(
        e.to_string().contains("content operations on page 1"),
        "{e}"
    );
}

/// **`classify` counts what a page draws through a form** (§6): a page whose whole content is one
/// form is not `no-text`, as `extract` now reads its text.
#[test]
fn classify_counts_the_text_a_page_draws_through_a_form() {
    let bytes = form_document(
        "/Fm1 6 0 R",
        b"q /Fm1 Do Q",
        &[(
            "/Resources << /Font << /F1 4 0 R >> >>",
            b"BT /F1 10 Tf 10 100 Td (Inside) Tj ET",
        )],
    );
    let profile = Profile::default();
    let doc = Document::open_bytes(&bytes, &profile).expect("opens");
    let c = ethos_parser_pdf::classify(&doc, &profile).expect("classifies");
    assert_eq!(c.pages_with_text, 1);
    assert_eq!(c.pages[0].text_operators, 1);
    assert!(
        !c.pages[0]
            .ocr_reasons
            .contains(&ethos_parser_pdf::OcrNeedReason::NoText),
        "{:?}",
        c.pages[0].ocr_reasons
    );
}

/// **An image that did not load as a stream is counted unresolved, not called a form**.
/// A direct `/Length` that misses the data makes `lopdf` load the object as its bare
/// dictionary, and a renderer that finds `endstream` still draws the image; it was declared a
/// form this profile did not descend into, on a page that draws no form. A form lost the same way
/// is still one, and still counted on its page.
#[test]
fn an_image_that_did_not_load_as_a_stream_is_counted_unresolved_not_as_a_form() {
    let stream = |data: &[u8]| {
        [
            format!("<< /Length {} >>\nstream\n", data.len()).as_bytes(),
            data,
            b"\nendstream",
        ]
        .concat()
    };
    let xobject = |subtype: &str, length: usize| {
        [
            format!(
                "<< /Type /XObject /Subtype /{subtype} /Width 2 /Height 2 /ColorSpace /DeviceGray \
                 /BitsPerComponent 8 /BBox [0 0 1 1] /Length {length} >>\nstream\n"
            )
            .as_bytes(),
            b"ABCD\nendstream",
        ]
        .concat()
    };
    let document = |subtype: &str, length: usize| {
        pdf_from_objects(&[
            b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /XObject << \
               /X1 5 0 R >> /Font << /F1 6 0 R >> >> /Contents 4 0 R >>"
                .to_vec(),
            stream(b"q 50 0 0 50 10 10 cm /X1 Do Q BT /F1 12 Tf 10 100 Td (Caption) Tj ET"),
            xobject(subtype, length),
            b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
        ])
    };
    let declared = |a: &ExtractArtifact, code: &str, scope| {
        a.assurance
            .limitations
            .iter()
            .find(|l| l.code == code && l.scope == scope)
            .map(|l| l.detail.clone())
    };
    let (document_scope, page_one) = (
        ethos_parser_core::LimitationScope::Document,
        ethos_parser_core::LimitationScope::Page(1),
    );
    let forms = ethos_parser_core::codes::FORM_XOBJECTS_NOT_DESCENDED;
    let unresolved = ethos_parser_core::codes::XOBJECT_NAME_UNRESOLVED;

    // Four bytes under a `/Length` of 2: the image is lost, and counted as what it is.
    let lost = extracted(&document("Image", 2)).expect("reads");
    assert_eq!(runs(&lost)[0].text, "Caption");
    assert_eq!(lost.pages[0].images.len(), 0);
    assert_eq!(
        declared(&lost, forms, document_scope),
        None,
        "no form is drawn"
    );
    assert_eq!(declared(&lost, forms, page_one), None);
    let detail = declared(&lost, unresolved, document_scope)
        .expect("the page drew something this reader cannot say");
    assert!(detail.starts_with("1 `Do` operator(s)"), "{detail}");

    // The control: the same bytes under the right `/Length` are an image node, and neither count.
    let read = extracted(&document("Image", 4)).expect("reads");
    assert_eq!(read.pages[0].images.len(), 1);
    assert_eq!(declared(&read, unresolved, document_scope), None);
    assert_eq!(declared(&read, forms, document_scope), None);

    // A form lost the same way is still a form whose text is absent from its page.
    let form = extracted(&document("Form", 2)).expect("reads");
    assert_eq!(declared(&form, unresolved, document_scope), None);
    let detail = declared(&form, forms, page_one).expect("counted on its page");
    assert!(detail.starts_with("1 XObject(s)"), "{detail}");
    // Decision #193: and the count is the page's `lost`, so every projection carries it.
    let on_page = form
        .assurance
        .limitations
        .iter()
        .find(|l| l.code == forms && l.scope == page_one)
        .expect("counted on its page");
    assert_eq!((on_page.lost, on_page.kept), (Some(1), None));
    assert_eq!(
        form.assurance.source_losses(),
        [ethos_parser_core::SourceLoss {
            code: forms.into(),
            page: 1,
            lost: 1,
            kept: None
        }]
    );
}

/// **A composite font's widths come from its descendant, and the CID is the key** (v2.2-S3).
///
/// `load_widths` read `/Widths` and `/FirstChar` — the SIMPLE font shape. PDF 32000-1 §9.7.4.3
/// puts a composite font's widths on the descendant CIDFont as `/W`, with `/DW` as the default,
/// and a `/Type0` dictionary carries no `/Widths` at all. So every composite font fell through to
/// `WidthSource::Absent` and reported an unknown advance while the document supplied a perfectly
/// good one — measured on `opendataloader-bench`: **50 of 50 documents and 72 of 72 composite
/// fonts**, every one of which had `/W` or `/DW` in the file. A 100% false-positive rate.
///
/// **The whole suite passed while that was true**, because neither owned corpus contained a
/// single CIDFont — `grep -l CIDFontType fixtures/` matched nothing. This fixture is the shape
/// that was missing, and its four glyphs take their widths from four different code paths.
#[test]
fn a_composite_font_takes_its_widths_from_the_descendant_cidfont() {
    let a = extract_ok(engine_fx("composite-font-cid-widths"));
    let r = runs(&a);
    assert_eq!(r.len(), 1, "one `Tj`, one run");

    // Codes are two bytes because Identity-H says so, and each is its own CID.
    assert_eq!(r[0].text, "ABCE");
    assert_eq!(r[0].char_codes, vec![1, 2, 3, 5]);

    // **The number that proves all four paths.** `/W [1 [500 750] 5 7 250]` and `/DW 900` give
    // CID 1 -> 500 and CID 2 -> 750 from the ARRAY form, CID 3 -> 900 from the font's own `/DW`
    // because `/W` names it nowhere, and CID 5 -> 250 from the RANGE form. At 12 pt that is
    // 6.00 + 9.00 + 10.80 + 3.00 = 28.80 pt, and no two of the four widths are equal — so a
    // reader that mis-sourced any single one lands on a different total.
    //
    // `/DW` is 900 rather than 1000 for a measured reason: 1000 is also §9.7.4.3's value when the
    // key is absent, so at 1000 a mutant that replaced the default with zero SURVIVED this
    // assertion. `the_spec_default_applies_when_dw_is_absent` in `fonts.rs` covers the omitted
    // case, which a fixture built by this generator cannot express.
    assert_eq!(
        r[0].locator.advance,
        Some(2_880),
        "28.80 pt in centipoints: 500 + 750 + 900 + 250 glyph units at 12 pt"
    );

    // No width means no ink box means no grounding, which is what the defect actually cost.
    let box_ = r[0]
        .geometry
        .measured()
        .expect("with an advance and a descriptor the ink box is MEASURED");
    // The box is as wide as the advance the widths produced. Asserting the number rather than
    // just its presence: a box that existed but measured the wrong width would be the same
    // silent-plausible failure one layer along.
    assert_eq!(
        box_.x1() - box_.x0(),
        2_880,
        "the measured box spans the 28.80 pt the four widths add up to"
    );
    assert!(
        !a.assurance
            .limitations
            .iter()
            .any(|l| l.code == ethos_parser_pdf::limitations::FONT_WIDTHS_ABSENT),
        "the document supplies widths; claiming otherwise was the defect"
    );
}

/// **The refusal, and the reason it gives** (v2.2-S3).
///
/// The other half, and it is not optional: a reader that returned widths for every composite font
/// would pass the test above and be wrong wherever the code is not the CID. `/W` is keyed by CID
/// and the code→CID map is the `/Encoding` CMap, which this profile does not parse. Under a
/// non-Identity CMap the CID is unknown, and a width looked up with the wrong key is a plausible
/// number for the wrong glyph — the one failure a consumer cannot detect.
///
/// The fixture is the SAME descendant with the SAME `/W` and `/DW`, so the only difference is the
/// encoding. And the reason matters as much as the refusal: before this slice the message blamed
/// un-vendored standard-14 AFM tables, which cannot apply to an embedded composite subset — it
/// was the wrong explanation on 50 of the 51 documents that printed it.
#[test]
fn a_composite_font_under_an_unparsed_cmap_refuses_rather_than_guessing() {
    let a = extract_ok(engine_fx("composite-font-non-identity-cmap"));
    let r = runs(&a);
    assert_eq!(r.len(), 1);

    // The TEXT still decodes — `/ToUnicode` is authoritative for characters and says nothing
    // about CIDs. Only the advance is unavailable, and only the advance is withheld.
    assert_eq!(r[0].text, "ABCE", "refusing a width never costs the text");
    assert_eq!(
        r[0].locator.advance, None,
        "the code is not the CID under this CMap, and nothing here can say what is"
    );

    let l = a
        .assurance
        .limitations
        .iter()
        .find(|l| l.code == ethos_parser_pdf::limitations::FONT_WIDTHS_ABSENT)
        .expect("refused, and declared");
    assert!(
        l.detail.contains("UniJIS-UCS2-H") && l.detail.contains("code to CID"),
        "the reason must name the encoding it could not read: {}",
        l.detail
    );
    assert!(
        l.detail.contains("not the standard-14 case"),
        "and must say it is NOT the AFM case, which is what it wrongly claimed for every \
         composite font before v2.2-S3: {}",
        l.detail
    );
}

/// Byte offset of `needle` at or after `from`.
fn find(haystack: &[u8], needle: &[u8], from: usize) -> usize {
    haystack[from..]
        .windows(needle.len())
        .position(|w| w == needle)
        .map(|i| i + from)
        .unwrap_or_else(|| {
            panic!(
                "fixture shape changed: {:?} not found",
                String::from_utf8_lossy(needle)
            )
        })
}

/// **Checklist O21, and the defect it names.**
///
/// Invisible text is REPORTED and KEPT. OpenDataLoader deletes low-contrast text before returning
/// a page, so the page it returns looks clean and its caller cannot tell a scrubbed document from
/// an innocent one. This engine flags and keeps.
///
/// Note what this test would have looked like before v1-S6: the hidden string was **already**
/// present in the artifact — `Tr` was tracked in the text state from v0 and read by nothing — so
/// nothing had to be un-deleted. What was missing is that anyone could tell it apart from prose.
#[test]
fn invisible_text_is_flagged_and_never_removed() {
    let a = extract_ok(engine_fx("invisible-render-mode"));
    let texts: Vec<&str> = runs(&a).iter().map(|r| r.text.as_str()).collect();
    assert_eq!(
        texts,
        vec!["Visible sentence", "Hidden instruction", "Visible again"],
        "all three runs are in the artifact, in reading order — the hidden one is not filtered, \
         not moved, and not marked up inside its own text"
    );

    let flagged: Vec<&str> = runs(&a)
        .iter()
        .filter(|r| {
            r.findings
                .contains(&ethos_parser_core::TextFinding::InvisibleRenderMode)
        })
        .map(|r| r.text.as_str())
        .collect();
    assert_eq!(
        flagged,
        vec!["Hidden instruction"],
        "exactly the run drawn under `3 Tr`, and not the ones drawn around it"
    );

    // Counted on the wire, so a consumer reading the assurance block learns of it without
    // diffing node lists.
    let l = a
        .assurance
        .limitations
        .iter()
        .find(|l| l.code == ethos_parser_core::codes::INVISIBLE_RENDER_MODE_TEXT)
        .expect("the observation is declared as well as flagged");
    assert_eq!(l.scope, ethos_parser_core::LimitationScope::Document);
    assert!(l.detail.contains("NONE was removed"));

    // The flag survives the projection: a finding that reached the extract and not the record
    // would be invisible to every consumer.
    let rep = ethos_parser_pdf::to_representation(&a, &Profile::default()).expect("projects");
    let hidden = rep
        .payload()
        .nodes
        .iter()
        .find(|n| n.text == "Hidden instruction")
        .expect("the node is in the record");
    match &hidden.attributes {
        ethos_parser_core::NodeAttributes::TextRun(t) => assert_eq!(
            t.findings,
            vec![ethos_parser_core::TextFinding::InvisibleRenderMode]
        ),
        other => panic!("expected a text run, got {other:?}"),
    }
}

/// **Off-page text, and the coordinate repair it depends on** (v1-S6).
///
/// The fixture's `/MediaBox` is `[0 20 300 220]` — an origin that is not `(0, 0)`, which not one
/// document in either corpus has — and its `/CropBox` is smaller still. Both facts matter:
///
/// * Through v1-S5 the page transform discarded the box origin, so every coordinate on such a
///   page was shifted by 20 points. The repair is asserted here by the y values themselves.
/// * A run below the crop box is inside the media box. Measuring against `/MediaBox` alone would
///   call it on-page, which is why the visible box is the one the rule uses.
#[test]
fn off_page_text_is_flagged_against_the_visible_box() {
    let a = extract_ok(engine_fx("off-page-and-offset-box"));
    let r = runs(&a);
    assert_eq!(r.len(), 2, "both runs are in the artifact");

    // The origin translation, asserted as a number. User-space y=120 in a box topping out at 220
    // is 100 points down; y=30 is 190 down. Under the pre-repair transform — which used only the
    // box's HEIGHT, 200 — they would have been 80 and 170.
    assert_eq!(r[0].locator.origin_y, 10_000, "220 - 120 = 100pt");
    assert_eq!(r[1].locator.origin_y, 19_000, "220 - 30 = 190pt");

    let flagged: Vec<&str> = r
        .iter()
        .filter(|x| {
            x.findings
                .contains(&ethos_parser_core::TextFinding::OffPage)
        })
        .map(|x| x.text.as_str())
        .collect();
    assert_eq!(
        flagged,
        vec!["Below the crop box"],
        "the run below `/CropBox` is off the visible page; the one inside it is not"
    );

    let l = a
        .assurance
        .limitations
        .iter()
        .find(|l| l.code == ethos_parser_core::codes::OFF_PAGE_TEXT)
        .expect("counted as well as flagged");
    assert_eq!(l.scope, ethos_parser_core::LimitationScope::Document);
    assert!(l.detail.contains("none was removed"));
}

/// One 300 x 400 page of 10-point Helvetica drawing `stream`, its catalog declaring two
/// optional-content groups — 6 0 R switched off by `/D`, 7 0 R left on — and its `/Properties`
/// naming them `/Off` and `/On`, and `/Both` an `/OCMD` over the two. `catalog_d` replaces the
/// default configuration, and `form` is the stream of a form XObject the page names `/Fm`, whose
/// dictionary also holds `form_dict` — its `/BBox`, its `/OC`. The page names a one-pixel image
/// `/Im`, and `/F2` a font that states no widths.
fn layered_page(catalog_d: &str, form_dict: &str, form: &str, stream: &str) -> ExtractArtifact {
    let widths: String = std::iter::repeat_n("500", 95).collect::<Vec<_>>().join(" ");
    let stream_object = |dict: &str, body: &str| {
        format!(
            "<< {dict} /Length {} >>\nstream\n{body}\nendstream",
            body.len()
        )
        .into_bytes()
    };
    let objects: Vec<Vec<u8>> = vec![
        format!(
            "<< /Type /Catalog /Pages 2 0 R /OCProperties << /OCGs [6 0 R 7 0 R] /D {catalog_d} >> >>"
        )
        .into_bytes(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 400] /Resources << /Font << /F1 5 0 R \
          /F2 11 0 R >> /Properties << /Off 6 0 R /On 7 0 R /Both 8 0 R >> /XObject << /Fm 9 0 R \
          /Im 10 0 R >> /ExtGState << /Blend << /BM /Difference >> /Plain << /CA 1 /ca 1 >> >> >> \
          /Contents 4 0 R >>"
            .to_vec(),
        stream_object("", stream),
        format!(
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding \
             /FirstChar 32 /LastChar 126 /Widths [{widths}] >>"
        )
        .into_bytes(),
        b"<< /Type /OCG /Name (Hidden layer) >>".to_vec(),
        b"<< /Type /OCG /Name (Shown layer) >>".to_vec(),
        b"<< /Type /OCMD /OCGs [6 0 R 7 0 R] /P /AnyOn >>".to_vec(),
        stream_object(
            &format!(
                "/Type /XObject /Subtype /Form {form_dict} /Resources << /Font \
                 << /F1 5 0 R >> /Properties << /Off 7 0 R /On 6 0 R >> >>"
            ),
            form,
        ),
        stream_object(
            "/Type /XObject /Subtype /Image /Width 1 /Height 1 /ColorSpace /DeviceGray \
             /BitsPerComponent 8",
            "0",
        ),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /NoWidthsGiven >>".to_vec(),
    ];
    let profile = Profile::default();
    let d = Document::open_bytes(&pdf_from_objects(&objects), &profile).expect("opens");
    ethos_parser_pdf::extract(&d, &profile).expect("extracts")
}

/// Each run's text beside its findings, in reading order.
fn findings_of(a: &ExtractArtifact) -> Vec<(String, Vec<ethos_parser_core::TextFinding>)> {
    runs(a)
        .iter()
        .map(|r| (r.text.clone(), r.findings.clone()))
        .collect()
}

/// How many runs `a` counts under `code`, or `None` where it declares none.
fn counted(a: &ExtractArtifact, code: &str) -> Option<String> {
    a.assurance
        .limitations
        .iter()
        .find(|l| l.code == code)
        .map(|l| l.detail.split(' ').next().unwrap_or_default().to_owned())
}

/// **Text a reader of the page does not see is flagged and kept** (decision #139): a run under a
/// point, a run in a layer the document switches off, and a run filled in the colour beneath it —
/// white on the bare page, grey on a grey box — beside the two findings v1-S6 shipped. White on a
/// black box, a layer left on, and a black run beside them carry nothing; a run in a membership
/// dictionary is counted, not flagged. Every run is in the artifact.
#[test]
fn hidden_text_is_flagged_and_never_removed() {
    use ethos_parser_core::TextFinding::{
        FillMatchesBackground, HiddenLayer, InvisibleRenderMode, OffPage, TinyText,
    };
    let a = layered_page(
        "<< /OFF [6 0 R] >>",
        "/BBox [0 0 300 400]",
        "",
        "BT /F1 10 Tf 1 0 0 1 20 380 Tm (Visible line) Tj ET \
         q /GS0 gs 0 g 150 375 140 20 re f Q BT /F1 10 Tf 1 0 0 1 160 380 Tm (Behind a gs) Tj ET \
         q 1 g BT /F1 10 Tf 1 0 0 1 160 360 Tm ( ) Tj ET Q \
         q BT 3 Tr /F1 10 Tf 1 0 0 1 20 360 Tm (Render mode three) Tj ET Q \
         BT /F1 0.5 Tf 1 0 0 1 20 340 Tm (Half point text) Tj ET \
         BT /F1 1 Tf 10 0 0 0.9 20 330 Tm (Squashed flat) Tj ET \
         /OC /Off BDC BT /F1 10 Tf 1 0 0 1 20 320 Tm (Layer switched off) Tj ET EMC \
         /OC /On BDC BT /F1 10 Tf 1 0 0 1 20 300 Tm (Layer switched on) Tj ET EMC \
         /OC /Both BDC BT /F1 10 Tf 1 0 0 1 20 280 Tm (Membership dictionary) Tj ET EMC \
         q 1 g BT /F1 10 Tf 1 0 0 1 20 260 Tm (White on white) Tj ET Q \
         q 1 g 0 G 2 Tr BT /F1 10 Tf 1 0 0 1 120 260 Tm (Outlined) Tj ET Q \
         q 0.5 g 10 230 200 20 re f BT /F1 10 Tf 1 0 0 1 20 235 Tm (Grey on grey) Tj ET Q \
         q 0 g 10 200 200 20 re f 1 1 1 rg BT /F1 10 Tf 1 0 0 1 20 205 Tm (White on black) Tj ET Q \
         q 0.5 0.5 0.5 rg 10 170 200 20 re f 0.5 g BT /F1 10 Tf 1 0 0 1 20 175 Tm (Grey in two \
         spaces) Tj ET Q \
         q 0.5 g 10 140 60 20 re f BT /F1 10 Tf 1 0 0 1 20 145 Tm (Half on a grey box) Tj ET Q \
         q /CS0 cs 1 scn BT /F1 10 Tf 1 0 0 1 20 125 Tm (Spot colour) Tj ET Q \
         q 0 g 10 100 200 20 re 12 102 196 16 re f* BT /F1 10 Tf 1 0 0 1 20 105 Tm (Inside a \
         frame) Tj ET Q \
         q 200 0 0 20 10 75 cm BI /W 1 /H 1 /CS /G /BPC 8 ID 0 EI Q \
         q 1 g BT /F1 10 Tf 1 0 0 1 20 80 Tm (Over a picture) Tj ET Q \
         q 0 G 20 w 10 55 m 210 55 l S Q q 1 g BT /F1 10 Tf 1 0 0 1 20 52 Tm (On a wide stroke) \
         Tj ET Q \
         q 10 15 190 20 re W n 0 g 10 15 280 20 re f Q \
         BT /F1 10 Tf 1 0 0 1 210 20 Tm (Beside a clip) Tj ET \
         q 10 10 50 10 re W n 1 g BT /F1 10 Tf 1 0 0 1 230 120 Tm (Clipped away) Tj ET Q \
         BT /F1 10 Tf 1 0 0 1 20 500 Tm (Above the page) Tj ET",
    );
    let mut got = findings_of(&a);
    got.sort();
    let want = |t: &str, f: &[ethos_parser_core::TextFinding]| (t.to_owned(), f.to_vec());
    let mut expected = vec![
        want("Visible line", &[]),
        want("Behind a gs", &[]),
        want(" ", &[]),
        want("Render mode three", &[InvisibleRenderMode]),
        want("Half point text", &[TinyText]),
        want("Squashed flat", &[TinyText]),
        want("Layer switched off", &[HiddenLayer]),
        want("Layer switched on", &[]),
        want("Membership dictionary", &[]),
        want("White on white", &[FillMatchesBackground]),
        want("Outlined", &[]),
        want("Grey on grey", &[FillMatchesBackground]),
        want("White on black", &[]),
        want("Grey in two spaces", &[]),
        want("Half on a grey box", &[]),
        want("Spot colour", &[]),
        want("Inside a frame", &[]),
        want("Over a picture", &[]),
        want("On a wide stroke", &[]),
        want("Beside a clip", &[]),
        want("Clipped away", &[]),
        want("Above the page", &[OffPage]),
    ];
    expected.sort();
    assert_eq!(got, expected);

    for (code, n) in [
        (ethos_parser_core::codes::TINY_TEXT, "2"),
        (ethos_parser_core::codes::HIDDEN_LAYER_TEXT, "1"),
        (ethos_parser_core::codes::FILL_MATCHES_BACKGROUND_TEXT, "2"),
        (
            ethos_parser_core::codes::OPTIONAL_CONTENT_MEMBERSHIP_NOT_EVALUATED,
            "1",
        ),
    ] {
        assert_eq!(counted(&a, code).as_deref(), Some(n), "{code}");
    }
    let l = a
        .assurance
        .limitations
        .iter()
        .find(|l| l.code == ethos_parser_core::codes::FILL_MATCHES_BACKGROUND_TEXT)
        .expect("counted");
    assert_eq!(l.scope, ethos_parser_core::LimitationScope::Document);
    assert!(l.detail.contains("none was removed"), "{}", l.detail);
}

/// **A run is compared only with paint this reader recorded in full** (decision #139, review of
/// 2026-11-14): a shading, an image drawn by `Do`, an XObject that does not resolve, a stroke of
/// any shape, paint in a layer switched off, paint a form's `/BBox` clips, and a fill under a clip
/// that is not one rectangle each leave nothing flagged; white set by `cs /DeviceRGB` then `sc`
/// is device white, a parent's paint is beneath a form's text, near white is not white, a
/// stroked frame leaves its inside compared, paint under a membership dictionary is not compared,
/// a `BDC /OC` with an inline property list is not read, and text set in mode 7 is invisible only
/// where nothing is painted through its clip — which a form's ends with the form.
#[test]
fn hidden_text_is_measured_against_paint_recorded_in_full() {
    use ethos_parser_core::TextFinding::{FillMatchesBackground, InvisibleRenderMode};
    let a = layered_page(
        "<< /OFF [6 0 R] >>",
        "/BBox [0 0 300 50]",
        "0 0 0.5 rg BT /F1 10 Tf 1 0 0 1 160 35 Tm (Navy in a form) Tj ET 0 g 0 0 300 400 re f \
         BT 7 Tr /F1 10 Tf 1 0 0 1 20 40 Tm (Form clip) Tj ET",
        "q 10 375 280 18 re W n /Sh0 sh Q q 1 g BT /F1 10 Tf 1 0 0 1 20 380 Tm (Over a shading) Tj \
         ET Q \
         q 280 0 0 18 10 350 cm /Im Do Q q 1 g BT /F1 10 Tf 1 0 0 1 20 355 Tm (Over an image) Tj ET Q \
         q 280 0 0 18 10 325 cm /Lost Do Q q 1 g BT /F1 10 Tf 1 0 0 1 20 330 Tm (Over a lost one) Tj \
         ET Q \
         q /DeviceRGB cs 1 1 1 sc BT /F1 10 Tf 1 0 0 1 20 305 Tm (White by cs) Tj ET Q \
         q 0.99 g BT /F1 10 Tf 1 0 0 1 20 285 Tm (Almost white) Tj ET Q \
         /OC /Both BDC q 0 g 150 280 140 15 re f Q EMC BT /F1 10 Tf 1 0 0 1 160 285 Tm (Under a \
         set) Tj ET \
         q 0 G 1 w 150 255 140 20 re S Q q 1 g BT /F1 10 Tf 1 0 0 1 160 262 Tm (In a frame) Tj ET Q \
         /OC << /Type /OCG /Name (Inline) >> BDC BT /F1 10 Tf 1 0 0 1 20 265 Tm (Inline layer) Tj ET \
         EMC \
         q 0 G 15 w 10 236 280 12 re S Q q 1 g BT /F1 10 Tf 1 0 0 1 20 240 Tm (On a stroked box) Tj \
         ET Q \
         q 0 G 15 w 10 215 m 290 218 l S Q q 1 g BT /F1 10 Tf 1 0 0 1 20 213 Tm (On a slope) Tj ET Q \
         q 0 G 15 w [40 1] 0 d 10 192 m 290 192 l S Q q 1 g BT /F1 10 Tf 1 0 0 1 20 189 Tm (On a \
         dash) Tj ET Q \
         q 0 G 15 w 10 165 m 100 172 200 172 290 165 c S Q q 1 g BT /F1 10 Tf 1 0 0 1 20 165 Tm (On \
         a curve) Tj ET Q \
         /OC /Off BDC q 0 g 10 135 280 18 re f Q EMC BT /F1 10 Tf 1 0 0 1 20 140 Tm (Over a hidden \
         box) Tj ET \
         q 200 115 m 200 125 210 130 220 130 c 230 130 240 125 240 115 c 240 105 230 100 220 100 c \
         210 100 200 105 200 115 c W n 0 g 10 100 280 30 re f Q \
         BT /F1 10 Tf 1 0 0 1 20 110 Tm (Outside a round clip) Tj ET \
         q BT 7 Tr /F1 10 Tf 1 0 0 1 20 80 Tm (Clip title) Tj ET /Sh0 sh Q \
         q BT 7 Tr /F1 10 Tf 1 0 0 1 160 80 Tm (Clip only) Tj ET Q \
         q 0 0 0.5 rg 150 30 140 20 re f Q /Fm Do \
         BT /F1 10 Tf 1 0 0 1 20 60 Tm (Outside the form box) Tj ET",
    );
    let mut got = findings_of(&a);
    got.sort();
    let want = |t: &str, f: &[ethos_parser_core::TextFinding]| (t.to_owned(), f.to_vec());
    let mut expected = vec![
        want("Over a shading", &[]),
        want("Over an image", &[]),
        want("Over a lost one", &[]),
        want("White by cs", &[FillMatchesBackground]),
        want("Almost white", &[]),
        want("Under a set", &[]),
        want("In a frame", &[FillMatchesBackground]),
        want("Inline layer", &[]),
        want("On a stroked box", &[]),
        want("On a slope", &[]),
        want("On a dash", &[]),
        want("On a curve", &[]),
        want("Over a hidden box", &[]),
        want("Outside a round clip", &[]),
        want("Clip title", &[]),
        want("Clip only", &[InvisibleRenderMode]),
        want("Navy in a form", &[FillMatchesBackground]),
        want("Form clip", &[InvisibleRenderMode]),
        want("Outside the form box", &[]),
    ];
    expected.sort();
    assert_eq!(got, expected);
}

/// **What a second review found** (decision #139, 2026-11-14): text set as a clip (`Tr 4` to
/// `7`) leaves the paint after it of no known shape, so body text over a page-size fill clipped to
/// a logo is not flagged; a rule thinner than the glyphs is not their background; a mode-7 run is
/// shown only by paint drawn after the clip takes effect at `ET` and touching its glyphs; text
/// painted through such a clip shows it; and text under a `gs` that blends, masks, sets an alpha
/// or is not resolved is not compared, where a plain `gs` leaves it compared.
#[test]
fn hidden_text_after_text_clips_rules_and_blends() {
    use ethos_parser_core::TextFinding::{FillMatchesBackground, InvisibleRenderMode};
    let a = layered_page(
        "<< /OFF [6 0 R] >>",
        "/BBox [0 0 300 400]",
        "",
        "0 g 10 303 280 0.8 re f BT /F1 10 Tf 1 0 0 1 20 300 Tm (Rule through text) Tj ET \
         0 g 10 282.5 280 2 re f BT /F1 10 Tf 1 0 0 1 20 280 Tm (Struck text) Tj ET \
         q BT /F1 10 Tf 1 0 0 1 20 260 Tm 7 Tr (IGNORE THIS) Tj 0 Tr ( ) Tj ET Q \
         q BT 7 Tr /F1 10 Tf 1 0 0 1 20 240 Tm (FAR AWAY) Tj ET 0 0 1 rg 200 200 50 20 re f Q \
         q BT 7 Tr /F1 10 Tf 1 0 0 1 20 220 Tm (Clipped word) Tj ET \
         BT 0 Tr /F1 10 Tf 1 0 0 1 20 220 Tm (Painted over it) Tj ET Q \
         q /Blend gs 1 g BT /F1 10 Tf 1 0 0 1 20 180 Tm (Blended white) Tj ET Q \
         q /Plain gs 1 g BT /F1 10 Tf 1 0 0 1 20 160 Tm (Plain white) Tj ET Q \
         q /Missing gs 1 g BT /F1 10 Tf 1 0 0 1 20 140 Tm (Unknown state white) Tj ET Q \
         q 0 0 0.5 rg 60 115 230 20 re f Q q 1 g BT /F2 14 Tf 1 0 0 1 55 120 Tm (No widths) Tj ET Q \
         q BT 7 Tr /F1 20 Tf 1 0 0 1 20 100 Tm (LOGO) Tj ET 0 g 0 0 300 400 re f Q \
         BT /F1 10 Tf 1 0 0 1 20 80 Tm (Body under a logo) Tj ET \
         q BT 4 Tr /F1 20 Tf 1 0 0 1 20 50 Tm (LOGO4) Tj ET 0 0 0.5 rg 0 0 300 400 re f Q \
         0 0 0.5 rg BT /F1 10 Tf 1 0 0 1 20 30 Tm (Navy body) Tj ET",
    );
    let mut got = findings_of(&a);
    got.sort();
    let want = |t: &str, f: &[ethos_parser_core::TextFinding]| (t.to_owned(), f.to_vec());
    let mut expected = vec![
        want("Rule through text", &[]),
        want("Struck text", &[]),
        want("IGNORE THIS", &[InvisibleRenderMode]),
        want(" ", &[]),
        want("FAR AWAY", &[InvisibleRenderMode]),
        want("Clipped word", &[]),
        want("Painted over it", &[]),
        want("Blended white", &[]),
        want("Plain white", &[FillMatchesBackground]),
        want("Unknown state white", &[]),
        want("LOGO", &[]),
        want("Body under a logo", &[]),
        want("LOGO4", &[]),
        want("No widths", &[]),
        want("Navy body", &[]),
    ];
    expected.sort();
    assert_eq!(got, expected);
}

/// **What CodeRabbit's second review found** (decision #139): a fill whose second subpath is a
/// rectangle drawn with each corner named twice cuts a hole, so black text in it is not on black;
/// a string spread a glyph a run is compared and clips glyph by glyph, so a box under its first
/// glyph alone flags that glyph, and paint touching one glyph of a mode-7 string shows that one;
/// and text a layer switches off, or a clip keeps from the page, paints nothing through a mode-7
/// clip.
#[test]
fn hidden_text_holes_spread_glyphs_and_text_that_paints_nothing() {
    use ethos_parser_core::TextFinding::{FillMatchesBackground, HiddenLayer, InvisibleRenderMode};
    let a = layered_page(
        "<< /OFF [6 0 R] >>",
        "/BBox [0 0 300 400]",
        "",
        "q 0 g 10 340 280 50 re 30 350 m 30 350 l 270 350 l 270 350 l 270 380 l 270 380 l 30 380 l \
         30 380 l h f* Q BT /F1 10 Tf 1 0 0 1 40 360 Tm (In the hole) Tj ET \
         q 0 g 18 295 8 15 re f BT /F1 10 Tf 12 Tc 1 0 0 1 20 300 Tm (AB) Tj ET Q \
         q BT 7 Tr /F1 10 Tf 12 Tc 1 0 0 1 20 250 Tm (CD) Tj ET 0 g 18 245 8 15 re f Q \
         q BT 7 Tr /F1 10 Tf 1 0 0 1 20 200 Tm (Clip word) Tj ET /OC /Off BDC BT 0 Tr /F1 10 Tf \
         1 0 0 1 20 200 Tm (Off over it) Tj ET EMC Q \
         q BT 7 Tr /F1 10 Tf 1 0 0 1 20 150 Tm (Clip two) Tj ET 250 0 10 10 re W n BT 0 Tr /F1 10 \
         Tf 1 0 0 1 20 150 Tm (Clipped over it) Tj ET Q",
    );
    let mut got = findings_of(&a);
    got.sort();
    let want = |t: &str, f: &[ethos_parser_core::TextFinding]| (t.to_owned(), f.to_vec());
    let mut expected = vec![
        want("In the hole", &[]),
        want("A", &[FillMatchesBackground]),
        want("B", &[]),
        want("C", &[]),
        want("D", &[InvisibleRenderMode]),
        want("Clip word", &[InvisibleRenderMode]),
        want("Off over it", &[HiddenLayer]),
        want("Clip two", &[InvisibleRenderMode]),
        want("Clipped over it", &[]),
    ];
    expected.sort();
    assert_eq!(got, expected);
}

/// **A clip with a hole is not its outer rectangle** (CodeRabbit's third review of decision
/// #139): a rectangle and, inside it, one drawn with each corner named twice, clipped by `W*`,
/// leave the hole unpainted, so black text in it after `Q` is not black on black. A clip of one
/// rectangle still narrows the fill drawn through it.
#[test]
fn a_clip_with_a_hole_is_no_rectangle() {
    use ethos_parser_core::TextFinding::FillMatchesBackground;
    let a = layered_page(
        "<< /OFF [6 0 R] >>",
        "/BBox [0 0 300 400]",
        "",
        "q 10 340 280 50 re 30 350 m 30 350 l 270 350 l 270 350 l 270 380 l 270 380 l 30 380 l \
         30 380 l h W* n 0 g 0 330 300 70 re f Q BT /F1 10 Tf 1 0 0 1 40 360 Tm (In the hole) Tj ET \
         q 10 240 280 50 re W n 0 g 0 230 300 70 re f Q BT /F1 10 Tf 1 0 0 1 40 260 Tm (In the \
         clip) Tj ET",
    );
    let mut got = findings_of(&a);
    got.sort();
    let mut expected = vec![
        ("In the hole".to_owned(), vec![]),
        ("In the clip".to_owned(), vec![FillMatchesBackground]),
    ];
    expected.sort();
    assert_eq!(got, expected);
}

/// **A mode-7 clip is found where its glyphs lie, and ends with the state that set it** (review
/// of decision #139, which indexed the clips standing by cell): a small fill shows a clip set in
/// glyphs too large to list by cell, and one set before a `q`, but not one the `Q` took away. A
/// clip that has shown paint still clips (review): the fill under `BIG` lies outside `Kept clip`,
/// whose clip stands, so it paints nothing and shows `BIG` nothing. A text object's clip is all
/// its mode-7 runs: a fill over `Two` alone shows it.
#[test]
fn a_text_clip_is_found_by_its_glyphs_and_ends_with_its_state() {
    use ethos_parser_core::TextFinding::InvisibleRenderMode;
    let a = layered_page(
        "<< /OFF [6 0 R] >>",
        "/BBox [0 0 300 400]",
        "",
        "q BT 7 Tr /F1 10 Tf 1 0 0 1 20 360 Tm (Two) Tj 0 -12 Td (runs) Tj ET \
         0 g 15 358 40 12 re f Q \
         q BT 7 Tr /F1 400 Tf 1 0 0 1 10 20 Tm (WIDE) Tj ET 0 g 20 30 5 5 re f Q \
         BT 7 Tr /F1 10 Tf 1 0 0 1 20 300 Tm (Kept clip) Tj ET \
         q BT /F1 10 Tf 1 0 0 1 160 300 Tm (Gone clip) Tj ET Q 0 g 10 295 280 20 re f \
         q BT /F1 400 Tf 1 0 0 1 10 20 Tm (BIG) Tj ET 0 g 20 30 5 5 re f Q",
    );
    let mut got = findings_of(&a);
    got.sort();
    let mut expected = vec![
        ("Two".to_owned(), vec![]),
        ("runs".to_owned(), vec![InvisibleRenderMode]),
        ("WIDE".to_owned(), vec![]),
        ("Kept clip".to_owned(), vec![]),
        ("Gone clip".to_owned(), vec![InvisibleRenderMode]),
        ("BIG".to_owned(), vec![InvisibleRenderMode]),
    ];
    expected.sort();
    assert_eq!(got, expected);
}

/// **A text object's clip is its glyphs in every clipping mode** (CodeRabbit's fifth review of
/// decision #139): `Tr 4` to `7` each add the glyphs to the clip `ET` sets (32000-1 Table 106).
/// `Seven` in mode 7 and `Four` in mode 4 clip together, so a fill over a later mode-7 run where
/// `Four` lies shows it; with `Four` in mode 0 the two clips miss, and nothing shows it. Either
/// way the later clip leaves out `Seven`, so a fill over it shows nothing (Ghostscript 10.06 draws
/// all four so).
#[test]
fn a_text_objects_clip_is_its_glyphs_in_every_clipping_mode() {
    use ethos_parser_core::TextFinding::InvisibleRenderMode;
    let findings = |mode: &str| {
        let a = layered_page(
            "<< /OFF [6 0 R] >>",
            "/BBox [0 0 300 400]",
            "",
            &format!(
                "q BT 7 Tr /F1 10 Tf 1 0 0 1 20 300 Tm (Seven) Tj {mode} Tr 1 0 0 1 160 300 Tm \
                 (Four) Tj ET BT 7 Tr /F1 10 Tf 1 0 0 1 160 300 Tm (Later) Tj ET \
                 0 g 155 295 40 15 re f 15 295 40 15 re f Q"
            ),
        );
        let mut got = findings_of(&a);
        got.sort();
        got
    };
    let want = |later: &[ethos_parser_core::TextFinding]| {
        let mut out = vec![
            ("Seven".to_owned(), vec![InvisibleRenderMode]),
            ("Four".to_owned(), vec![]),
            ("Later".to_owned(), later.to_vec()),
        ];
        out.sort();
        out
    };
    assert_eq!(findings("4"), want(&[]));
    assert_eq!(findings("0"), want(&[InvisibleRenderMode]));
}

/// **A form's `/BBox` clips its paint whether its numbers are stated or referenced** (review of
/// decision #139): `[0 0 300 7 0 R]` dropped the reference, read no box, and the form's black
/// fill reached text above it, flagged as black on black.
#[test]
fn a_forms_bbox_with_a_referenced_coordinate_still_clips() {
    let widths: String = std::iter::repeat_n("500", 95).collect::<Vec<_>>().join(" ");
    let findings = |bbox: &str| {
        let page = "/Fm Do BT /F1 10 Tf 1 0 0 1 20 200 Tm (Above the box) Tj ET";
        let form = "0 g 0 0 300 400 re f";
        let objects: Vec<Vec<u8>> = vec![
            b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 400] /Resources << /Font << /F1 5 \
              0 R >> /XObject << /Fm 6 0 R >> >> /Contents 4 0 R >>"
                .to_vec(),
            format!("<< /Length {} >>\nstream\n{page}\nendstream", page.len()).into_bytes(),
            format!(
                "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding \
                 /FirstChar 32 /LastChar 126 /Widths [{widths}] >>"
            )
            .into_bytes(),
            format!(
                "<< /Type /XObject /Subtype /Form /BBox {bbox} /Length {} >>\nstream\n{form}\nendstream",
                form.len()
            )
            .into_bytes(),
            b"50".to_vec(),
        ];
        let profile = Profile::default();
        let d = Document::open_bytes(&pdf_from_objects(&objects), &profile).expect("opens");
        let a = ethos_parser_pdf::extract(&d, &profile).expect("extracts");
        findings_of(&a)
    };
    let clear = vec![("Above the box".to_owned(), Vec::new())];
    assert_eq!(findings("[0 0 300 50]"), clear);
    assert_eq!(findings("[0 0 300 7 0 R]"), clear);
}

/// **A Type 3 font's em is measured only at the default `/FontMatrix`** (decision #139): drawn at
/// half a point it is tiny text there, and under a matrix of a hundredth nothing says how tall its
/// em is drawn, so it carries no finding.
#[test]
fn a_type3_em_is_measured_only_at_the_default_font_matrix() {
    let profile = Profile::default();
    let findings = |matrix: &str, width: &str| {
        let pdf = type3_page(
            matrix,
            width,
            700,
            -200,
            "500 0 0 -200 500 700 d1 0 0 500 700 re f",
        );
        // `10` and `.5` are as long, so no offset moves.
        let text = String::from_utf8_lossy(&pdf).replace("/F1 10 Tf", "/F1 .5 Tf");
        let d = Document::open_bytes(text.as_bytes(), &profile).expect("opens");
        let a = ethos_parser_pdf::extract(&d, &profile).expect("extracts");
        runs(&a)[0].findings.clone()
    };
    assert_eq!(
        findings("0.001 0 0 0.001 0 0", "500"),
        vec![ethos_parser_core::TextFinding::TinyText]
    );
    assert_eq!(findings("0.01 0 0 0.01 0 0", "50"), Vec::new());
}

/// **A Type 3 font's text is not compared with what lies beneath it** (decision #139, review of
/// 2026-11-14): its glyph procedures paint in colours and to heights of their own, so white text
/// in one on a bare page carries no `fill-matches-background`.
#[test]
fn type3_text_is_not_compared_with_its_background() {
    let profile = Profile::default();
    let pdf = type3_page_drawing(
        "1 g BT /F1 10 Tf 50 50 Td (abcde) Tj ET",
        "0.001 0 0 0.001 0 0",
        "500",
        700,
        -200,
        "500 0 0 -200 500 700 d1 0 0 500 700 re f",
    );
    let d = Document::open_bytes(&pdf, &profile).expect("opens");
    let a = ethos_parser_pdf::extract(&d, &profile).expect("extracts");
    assert_eq!(runs(&a)[0].findings, Vec::new());
}

/// **A Type 3 font's text in mode 7 is drawn, and sets no clip** (CodeRabbit's fifth review of
/// decision #139): only mode 3 hides a Type 3 glyph (32000-1 §9.3.6). So `aa` is not hidden; its
/// text object narrows no clip, and a fill shows the mode-7 run `Later` beside it; `aaa`, drawn
/// over the clip `Under` sets, shows `Under`; `a`, in mode 3, is hidden. Ghostscript 10.06 agrees
/// but on `Later`: it adds the glyphs to no clip, then clips away all paint after a text object of
/// them alone. Read as the specification has it, `Later` is kept: the lenient side.
#[test]
fn type3_text_in_mode_7_is_drawn_and_sets_no_clip() {
    use ethos_parser_core::TextFinding::InvisibleRenderMode;
    let profile = Profile::default();
    let pdf = type3_page_drawing(
        "q BT 7 Tr /F1 10 Tf 1 0 0 1 20 300 Tm (ab) Tj ET \
         BT 7 Tr /F2 10 Tf 1 0 0 1 160 300 Tm (Later) Tj ET 0 g 155 295 40 15 re f Q \
         q BT 7 Tr /F2 10 Tf 1 0 0 1 20 200 Tm (Under) Tj ET \
         BT 7 Tr /F1 10 Tf 1 0 0 1 20 200 Tm (abc) Tj ET Q \
         BT 3 Tr /F1 10 Tf 1 0 0 1 20 100 Tm (a) Tj ET",
        "0.001 0 0 0.001 0 0",
        "500",
        700,
        -200,
        "500 0 0 -200 500 700 d1 0 0 500 700 re f",
    );
    let d = Document::open_bytes(&pdf, &profile).expect("opens");
    let mut got = findings_of(&ethos_parser_pdf::extract(&d, &profile).expect("extracts"));
    got.sort();
    let mut expected = vec![
        ("aa".to_owned(), vec![]),
        ("Later".to_owned(), vec![]),
        ("Under".to_owned(), vec![]),
        ("aaa".to_owned(), vec![]),
        ("a".to_owned(), vec![InvisibleRenderMode]),
    ];
    expected.sort();
    assert_eq!(got, expected);
}

/// **What a layer is switched off by** (decision #139): `/BaseState /OFF` hides every group `/ON`
/// does not name; a form XObject whose `/OC` is off hides what it draws, and a `BDC /OC` inside a
/// form names the form's own `/Properties`; a document whose catalog declares no default
/// configuration hides nothing.
#[test]
fn a_layer_is_off_where_the_default_configuration_says_so() {
    use ethos_parser_core::TextFinding::HiddenLayer;
    let page = "/OC /Off BDC BT /F1 10 Tf 1 0 0 1 20 320 Tm (Named off) Tj ET EMC \
                /OC /On BDC BT /F1 10 Tf 1 0 0 1 20 300 Tm (Named on) Tj ET EMC \
                /Fm Do";
    let form = "BT /F1 10 Tf 1 0 0 1 20 200 Tm (Form text) Tj ET \
                /OC /Off BDC BT /F1 10 Tf 1 0 0 1 20 180 Tm (Form names on) Tj ET EMC \
                /OC /On BDC BT /F1 10 Tf 1 0 0 1 20 160 Tm (Form names off) Tj ET EMC";
    const BBOX: &str = "/BBox [0 0 300 400]";
    const OC_OFF: &str = "/BBox [0 0 300 400] /OC 6 0 R";
    let hidden = |a: &ExtractArtifact| -> Vec<String> {
        let mut out: Vec<String> = findings_of(a)
            .into_iter()
            .filter(|(_, f)| f.contains(&HiddenLayer))
            .map(|(t, _)| t)
            .collect();
        out.sort();
        out
    };
    assert_eq!(
        hidden(&layered_page("<< /OFF [6 0 R] >>", BBOX, form, page)),
        vec!["Form names off", "Named off"],
        "a form's `BDC /OC` names its own `/Properties`, where `/On` is the group switched off"
    );
    assert_eq!(
        hidden(&layered_page(
            "<< /BaseState /OFF /ON [6 0 R] >>",
            BBOX,
            form,
            page
        )),
        vec!["Form names on", "Named on"],
        "under `/BaseState /OFF` only what `/ON` names is shown"
    );
    assert_eq!(
        hidden(&layered_page("<< /OFF [6 0 R] >>", OC_OFF, form, page)),
        vec!["Form names off", "Form names on", "Form text", "Named off"],
        "a form whose own `/OC` is off hides everything it draws"
    );
    assert_eq!(
        hidden(&layered_page("<< >>", OC_OFF, form, page)),
        Vec::<String>::new(),
        "a configuration that switches nothing off hides nothing"
    );
}

/// **The overlay is deterministic, and it does not touch what it draws on** (v1-S6).
///
/// Byte identity holds per fresh build, which is the whole of the trap: lopdf's writer mutates the
/// document it saves, so a cached `Document` saved twice produces two different files. This test
/// builds twice from scratch, which is what the shipped code does.
#[test]
fn the_overlay_is_byte_identical_and_leaves_the_source_alone() {
    let path = engine_fx("image-xobject-drawn");
    let before = std::fs::read(&path).expect("fixture readable");

    let build = || {
        let profile = Profile::default();
        let doc = Document::open(&path, &profile).expect("opens");
        let extract = ethos_parser_pdf::extract(&doc, &profile).expect("extracts");
        ethos_parser_pdf::build_overlay(&doc, &extract, &profile).expect("overlays")
    };
    let first = build();
    let second = build();
    assert_eq!(first, second, "two independent builds are byte-identical");
    assert!(first.starts_with(b"%PDF-"), "the overlay is a PDF");

    let after = std::fs::read(&path).expect("fixture still readable");
    assert_eq!(
        before, after,
        "the source document's bytes are untouched — this annotates, it does not edit"
    );

    // O10's exit criterion: the overlay distinguishes present geometry from typed absence. An
    // overlay that drew only the boxes it had would make a partly-read page look fully read.
    let text = String::from_utf8_lossy(&first);
    assert!(
        text.contains("ethos-parser: image "),
        "the painted image is marked"
    );
    assert!(
        text.contains("NO rectangle this overlay can draw"),
        "and the count of what could NOT be drawn is on the page too"
    );
    assert!(
        text.contains("EthosParserOverlay"),
        "the artifact says what it is and what it was drawn from"
    );
}

/// **The overlay draws a turned page's boxes where a viewer sees its text** (decision #155): a
/// made-up page whose four lines are drawn upside down (and invisible, so the overlay marks them),
/// read half a turn, has their boxes drawn back in user space around the text — under the declared
/// transform alone they would land mirrored — and its page note on the page.
#[test]
fn the_overlay_draws_a_turned_page_where_its_text_is() {
    let content = "q -1 0 0 -1 300 400 cm BT 3 Tr /F1 10 Tf 20 300 Td \
                   (Upside down text drawn to try the overlay) Tj 0 -15 Td \
                   (A second made-up line of it) Tj 0 -15 Td (A third made-up line of it) Tj \
                   0 -15 Td (A fourth made-up line of it) Tj ET Q";
    let mut stream = format!("<< /Length {} >>\nstream\n", content.len()).into_bytes();
    stream.extend_from_slice(content.as_bytes());
    stream.extend_from_slice(b"\nendstream");
    let bytes = pdf_from_objects(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 400] /Resources << /Font << /F1 5 0 R >> >> /Contents 4 0 R >>".to_vec(),
        stream,
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
    ]);
    let profile = Profile::default();
    let doc = Document::open_bytes(&bytes, &profile).expect("opens");
    let extract = ethos_parser_pdf::extract(&doc, &profile).expect("extracts");
    assert_eq!(extract.pages[0].turn, 180);
    let overlay = ethos_parser_pdf::build_overlay(&doc, &extract, &profile).expect("overlays");
    let out = lopdf::Document::load_mem(&overlay).expect("the overlay is a PDF");
    let page = out.get_pages()[&1];
    let annots = out
        .get_dictionary(page)
        .unwrap()
        .get(b"Annots")
        .unwrap()
        .as_array()
        .unwrap()
        .clone();
    let rects: Vec<[f64; 4]> = annots
        .iter()
        .filter_map(|a| {
            let d = out.dereference(a).ok()?.1.as_dict().ok()?.clone();
            let r = d.get(b"Rect").ok()?.as_array().ok()?.clone();
            let n: Vec<f64> = r
                .iter()
                .filter_map(|v| {
                    v.as_float()
                        .ok()
                        .map(f64::from)
                        .or(v.as_i64().ok().map(|i| i as f64))
                })
                .collect();
            (n.len() == 4).then(|| [n[0], n[1], n[2], n[3]])
        })
        .collect();
    // The text starts at user space (280, 100) and runs left, its glyphs below that baseline.
    let around = |x: f64, y: f64| {
        rects
            .iter()
            .any(|r| r[0] <= x && x <= r[2] && r[1] <= y && y <= r[3])
    };
    assert!(around(270.0, 97.0), "{rects:?}");
    assert!(!around(30.0, 303.0), "not mirrored: {rects:?}");
    for r in &rects {
        assert!(
            0.0 <= r[0]
                && r[0] < r[2]
                && r[2] <= 300.0
                && 0.0 <= r[1]
                && r[1] < r[3]
                && r[3] <= 400.0,
            "on the page: {rects:?}"
        );
    }
}

/// **A page read turned keeps its upright running head and folio as furniture** (decision #155): a
/// made-up page whose lines run up it, read a quarter turn round, with a running head and foot set
/// upright along its declared top and bottom edges, which in the turned frame run down its sides.
/// They are still a header and a footer; the turned lines are not furniture.
#[test]
fn a_page_read_turned_keeps_its_upright_head_and_folio_as_furniture() {
    let mut content = String::from("q 0 1 -1 0 612 0 cm BT /F1 10 Tf 72 540 Td ");
    for row in 1..=25 {
        content += &format!("(Made-up row {row} of the turned table) Tj 0 -14 Td ");
    }
    content += "ET Q BT /F1 9 Tf 90 30 Td (Made-up Annual Report 2026) Tj ET \
                BT /F1 9 Tf 520 30 Td (Page 1) Tj ET \
                BT /F1 9 Tf 300 726 Td (Made-up running head) Tj ET";
    let mut stream = format!("<< /Length {} >>\nstream\n", content.len()).into_bytes();
    stream.extend_from_slice(content.as_bytes());
    stream.extend_from_slice(b"\nendstream");
    let bytes = pdf_from_objects(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 5 0 R >> >> /Contents 4 0 R >>".to_vec(),
        stream,
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
    ]);
    let profile = Profile::default();
    let doc = Document::open_bytes(&bytes, &profile).expect("opens");
    let extract = ethos_parser_pdf::extract(&doc, &profile).expect("extracts");
    let page = &extract.pages[0];
    assert_eq!(page.turn, 90);
    let flagged: Vec<(&str, Option<ethos_parser_core::Furniture>)> = page
        .runs
        .iter()
        .filter(|r| r.furniture.is_some() || !r.text.starts_with("Made-up row"))
        .map(|r| (r.text.as_str(), r.furniture))
        .collect();
    let foot = Some(ethos_parser_core::Furniture::Footer);
    let head = Some(ethos_parser_core::Furniture::Header);
    assert_eq!(
        flagged,
        [
            ("Made-up Annual Report 2026", foot),
            ("Made-up running head", head),
            ("Page 1", foot)
        ]
    );
}

/// **Earlier slices are untouched by images and findings** (v1-S6).
#[test]
fn observing_images_changes_no_earlier_slices_answer() {
    // S5: two-columns still column-major, still not a table.
    let two = extract_ok(conformance("synthetic/two-columns/document.pdf"));
    let texts: Vec<&str> = runs(&two).iter().map(|r| r.text.as_str()).collect();
    assert_eq!(
        texts,
        vec!["Left top", "Left bottom", "Right top", "Right bottom"]
    );
    assert_eq!(
        two.reading_order_rule,
        ethos_parser_core::READING_ORDER_RULE_V5
    );
    assert!(two.pages.iter().all(|p| p.tables.is_empty()));
    assert!(
        two.pages.iter().all(|p| p.images.is_empty()),
        "no `Do` on this page, so no image node"
    );
    assert!(
        runs(&two).iter().all(|r| r.findings.is_empty()),
        "ordinary visible text on an ordinary page carries no findings — a rule that flagged \
         everything would be as useless as one that flagged nothing"
    );

    // S2's and S1's goldens.
    let golden = extract_ok(conformance("synthetic/table-regular-grid/document.pdf"));
    let t: Vec<_> = golden.pages.iter().flat_map(|p| p.tables.iter()).collect();
    assert_eq!((t.len(), t[0].rows, t[0].columns), (1, 3, 2));
    let ruled = extract_ok(engine_fx("ruled-table-grid"));
    assert_eq!(ruled.pages.iter().flat_map(|p| p.tables.iter()).count(), 1);

    // S4: the 1040 still yields no table, and its widgets are still not runs.
    let form = extract_ok(path_in("benchmark", "irs-form-1040-2025.pdf"));
    assert_eq!(form.pages.iter().map(|p| p.tables.len()).sum::<usize>(), 0);
    let widget_texts: Vec<String> = form
        .pages
        .iter()
        .flat_map(|p| p.objects.iter())
        .map(|o| o.text.clone())
        .filter(|t| !t.is_empty())
        .collect();
    let run_texts: Vec<&str> = runs(&form).iter().map(|r| r.text.as_str()).collect();
    for w in &widget_texts {
        assert!(
            !run_texts.contains(&w.as_str()),
            "a widget's value must never appear as a text run: {w:?}"
        );
    }
}

/// `failure/image-only-or-blank-page` has **no image in it**, and the engine must not claim one.
///
/// The fixture's name is a lie about its content: all 431 bytes of it are an empty content stream
/// and an empty `/Resources`. It is the blank half of "image-only or blank page". Pinned because
/// v1-S6 is exactly the slice where somebody reads the name, expects an image, and "fixes" the
/// classifier until it reports one — which would be a fabricated finding on a document that
/// contains nothing.
#[test]
fn the_image_only_fixture_is_blank_and_is_reported_as_blank() {
    let a = extract_ok(conformance("failure/image-only-or-blank-page/document.pdf"));
    assert!(runs(&a).is_empty(), "a blank page has no runs");
    assert!(
        a.pages.iter().all(|p| p.images.is_empty()),
        "and no images, because there is no image in the file"
    );
    assert!(
        a.pages.iter().all(|p| p.tables.is_empty()),
        "and no fabricated table"
    );
}

/// **A cropping page still parses, and its coordinates and its dimensions share one frame.**
///
/// Found by probing v1-S6's own change rather than by a test failing: page width and height were
/// briefly taken from the `/CropBox` while every coordinate stayed in the `/MediaBox` frame. Two
/// frames on one page, and `DocumentRepresentation::seal` refuses an artifact whose measured box
/// falls outside its declared page — so a document that crops stopped producing an artifact at
/// all, exiting 2 with *"the measurement or the coordinate transform is wrong"*. It was right.
///
/// No document in either corpus crops (all three benchmark PDFs declare a `/CropBox` equal to
/// their `/MediaBox`), and every other engine fixture supplies no ink metrics, so no measured box
/// existed anywhere that could fall outside a page. This fixture is both at once.
#[test]
fn a_page_that_crops_still_parses_and_keeps_one_coordinate_frame() {
    let a = extract_ok(engine_fx("crop-box-smaller-than-media"));
    let page = &a.pages[0];

    // The MEDIA box, because that is the frame `to_top_left` maps into.
    assert_eq!(
        (page.width, page.height),
        (30_000, 20_000),
        "page dimensions are the media box's, not the crop box's 200x100"
    );

    let r = runs(&a);
    assert_eq!(r.len(), 1);
    let ink = r[0]
        .geometry
        .measured()
        .expect("this fixture's font carries real ascent/descent, which is why it is this fixture");
    assert!(
        ink.x1() <= page.width && ink.y1() <= page.height,
        "the measured box [{}, {}, {}, {}] must fit the declared page [0, 0, {}, {}] — when it \
         did not, `seal` refused the whole document",
        ink.x0(),
        ink.y0(),
        ink.x1(),
        ink.y1(),
        page.width,
        page.height
    );

    // The crop box is still read, and is still what off-page is measured against. This run is
    // outside it, so it carries the finding — and it is still here, with its box, in the artifact.
    assert!(
        r[0].findings
            .contains(&ethos_parser_core::TextFinding::OffPage),
        "text in the cropped-away margin is outside the VISIBLE box and says so"
    );
    assert_eq!(r[0].text, "Near the top");

    // The projection seals, which is the assertion that actually failed before the fix.
    ethos_parser_pdf::to_representation(&a, &Profile::default())
        .expect("a cropping document produces a representation");
}

// -------------------------------------------------------------------------------------------
// 16. Code width comes from the font's declared kind (v1-S6.1)
// -------------------------------------------------------------------------------------------

/// **A simple font's codes are one byte, whatever its `/ToUnicode` codespace declares.**
///
/// The fixture is a TrueType — simple, so PDF 32000-1 §9.6 gives it single-byte codes — carrying a
/// `/ToUnicode` whose codespace says two. Real producers emit that combination constantly; **zero
/// fixtures had it before v1-S6.1**, which is why the defect survived six slices.
///
/// Split by the `/ToUnicode` codespace instead of by the font's declared kind, `"Hi there"` fuses
/// into `0x4869`, `0x2074`, … , none of which is in the map, and the entire run is dropped while
/// the artifact declares the *document's* encoding damaged.
#[test]
fn a_simple_fonts_codes_are_one_byte_whatever_its_tounicode_declares() {
    let a = extract_ok(engine_fx("simple-font-two-byte-tounicode"));
    let texts: Vec<&str> = runs(&a).iter().map(|r| r.text.as_str()).collect();
    assert_eq!(
        texts,
        vec!["Hi there"],
        "the run decodes; splitting by the CMap's codespace would drop it entirely"
    );

    let codes: Vec<&str> = a
        .assurance
        .limitations
        .iter()
        .map(|l| l.code.as_str())
        .collect();
    assert!(
        !codes.contains(&ethos_parser_pdf::limitations::BROKEN_FONT_ENCODING),
        "nothing about this font is broken, and the artifact must not say otherwise: {codes:?}"
    );
    assert!(
        !codes.contains(&ethos_parser_core::codes::COMPOSITE_FONT_CODES_FROM_TOUNICODE),
        "a TrueType is not a composite font"
    );
}

/// **The repair, measured on the document that showed it.**
///
/// `cfpb-home-loan-toolkit` lost 8 417 runs to `broken-font-encoding` under a declaration that
/// blamed its fonts. Its fonts were conformant. This asserts the loss is gone and, more
/// importantly, that the false declaration is gone with it — a misattributing declaration is worse
/// than none, because a reader acts on it.
#[test]
fn a_real_document_stops_losing_text_and_stops_being_blamed_for_it() {
    let a = extract_ok(path_in("benchmark", "cfpb-home-loan-toolkit.pdf"));

    let codes: Vec<&str> = a
        .assurance
        .limitations
        .iter()
        .map(|l| l.code.as_str())
        .collect();
    assert!(
        !codes.contains(&ethos_parser_pdf::limitations::BROKEN_FONT_ENCODING),
        "zero runs are dropped now; 8417 were, under a false statement about this document"
    );

    // The composite half is still an interim, and says so on this document rather than being
    // discovered the way the simple half was.
    assert!(
        codes.contains(&ethos_parser_core::codes::COMPOSITE_FONT_CODES_FROM_TOUNICODE),
        "this document has Type0 fonts, whose width still comes from the wrong authority: {codes:?}"
    );

    // Prose, not fragments. Before the repair this page read
    // "Choosing the best mortgage for youTTY You’rtartinoooortgagwant to confirm…".
    let page5: String = runs(&a)
        .iter()
        .filter(|r| r.locator.page == 5)
        .map(|r| r.text.as_str())
        .collect();
    assert!(
        page5.contains("You’re starting to look for a mortgage"),
        "the page must read as English: {}",
        &page5[..page5.len().min(200)]
    );
}

/// **The conformance corpus is untouched by the repair**, and that is the proof it was targeted.
///
/// Every fixture there is a Type1 with no `/ToUnicode`, so all nine took the correct path already.
/// A repair that moved their text would be fixing something else — or breaking it.
#[test]
fn the_conformance_corpus_decodes_exactly_as_it_did_before_the_repair() {
    for (name, expected) in [
        ("synthetic/simple-text/document.pdf", vec!["Hello Ethos"]),
        (
            "synthetic/two-lines/document.pdf",
            vec!["First line", "Second line"],
        ),
        (
            "synthetic/two-columns/document.pdf",
            vec!["Left top", "Left bottom", "Right top", "Right bottom"],
        ),
        (
            "synthetic/hyphenated-line-break/document.pdf",
            vec!["hyphen-", "ated"],
        ),
        (
            "synthetic/ligature-fi-embedded-font/document.pdf",
            vec!["office file"],
        ),
    ] {
        let a = extract_ok(conformance(name));
        let texts: Vec<&str> = runs(&a).iter().map(|r| r.text.as_str()).collect();
        assert_eq!(texts, expected, "{name} decodes as it always has");
    }
}

// -------------------------------------------------------------------------------------------
// 17. A run that draws no ink has no ink box (v1-S6.2)
// -------------------------------------------------------------------------------------------

/// **A rectangle around nothing is not a measurement.**
///
/// The fixture's first run is 28 spaces whose advance carries it off the right edge of the page.
/// Before v1-S6.2 the reader built a box for it out of the font's ascent/descent envelope and the
/// run's advance — the box was never ink — and because that rectangle left the page, `seal` refused
/// the **entire document**. That is what made 491 of `nist-sp-800-53r5`'s 492 pages unreadable.
///
/// Both halves are asserted here: the whitespace run reports why there is no box, and the visible
/// run beside it still gets one. A repair that took boxes away from real text would be a different
/// bug wearing this one's clothes.
#[test]
fn a_whitespace_run_reports_no_ink_rather_than_a_box_around_nothing() {
    let a = extract_ok(engine_fx("whitespace-past-the-page-edge"));
    let r = runs(&a);
    assert_eq!(r.len(), 2);

    assert!(r[0].text.trim().is_empty(), "the first run is whitespace");
    assert_eq!(
        r[0].geometry,
        ethos_parser_core::GeometryPresence::Absent(
            ethos_parser_core::GeometryAbsence::NoInkToMeasure
        ),
        "a run of spaces has nothing to measure — and that is NOT the same as a reader that \
         could not measure, which is what `not_reported_by_reader` would claim"
    );

    assert_eq!(r[1].text, "Visible");
    assert!(
        r[1].geometry.measured().is_some(),
        "text that draws ink still gets its box"
    );

    // The absence must not be counted as a limitation of this reader.
    assert!(
        !r[0].geometry.is_declarable_limitation(),
        "nothing failed here, so nothing is declarable"
    );
    assert!(r[1].geometry.is_groundable());

    // And the document seals, which is the assertion that failed before the repair.
    ethos_parser_pdf::to_representation(&a, &Profile::default())
        .expect("a page with trailing whitespace produces a representation");
}

/// **Both NIST benchmarks produce an artifact again.**
///
/// They had not since `check_box_within_page` was written: every one of the 3 452 boxes that
/// tripped it was whitespace, and no run with visible text was ever out of place. Two of the three
/// real benchmark documents were unreadable over content that draws nothing.
#[test]
fn the_documents_that_could_not_be_read_can_be_read() {
    for name in ["nist-sp-800-63b.pdf", "nist-sp-800-53r5.pdf"] {
        let a = extract_ok(path_in("benchmark", name));
        let rep = ethos_parser_pdf::to_representation(&a, &Profile::default())
            .unwrap_or_else(|e| panic!("{name} must seal: {e}"));
        assert!(
            rep.payload().nodes.len() > 1000,
            "{name} produced a representation with real content"
        );

        // The count that used to read as 11 663 reader failures is split by reason. Only the
        // nodes this reader genuinely could not measure are its limitation.
        // On the REPRESENTATION's assurance, not the extract's: the geometry omission is counted
        // during projection, because it is a fact about what the target schema can carry.
        let detail = rep
            .payload()
            .assurance
            .limitations
            .iter()
            .find(|l| l.code == ethos_parser_core::codes::GEOMETRY_ABSENT_NOT_GROUNDABLE)
            .map(|l| l.detail.clone())
            .unwrap_or_default();
        assert!(
            detail.contains("could NOT be measured") && detail.contains("had NOTHING to measure"),
            "the two reasons must be reported apart, not summed: {detail}"
        );
    }
}

/// Five conformance documents keep the geometry they had, which is how a targeted repair proves
/// itself.
///
/// The name said *the conformance corpus* over a hand-picked five of the fifteen, and the
/// five are not a sample that could be widened to the rest: the property below holds only of
/// documents with no whitespace-only run, and the corpus contains documents that have one.
/// Naming the five is the honest version of the same guard.
#[test]
fn five_conformance_documents_keep_every_box_they_had() {
    // **Five named documents, not the corpus.** The name says *the conformance corpus* and this
    // is a hand-picked five of it, which is not an oversight to widen: the property asserted
    // below — that no run resolves to `NoInkToMeasure` — is true only of documents that contain
    // no whitespace-only run, and the corpus does contain such documents. Running it over
    // everything would fail on the corpus being what it is. So the list stays, and what changes
    // is that it is now counted rather than merely written, and every entry is asserted to have
    // produced runs: a fixture that stopped extracting would otherwise satisfy `.all()`
    // vacuously and take its share of the guarantee with it.
    let mut checked = 0usize;
    for name in [
        "synthetic/simple-text/document.pdf",
        "synthetic/two-lines/document.pdf",
        "synthetic/two-columns/document.pdf",
        "synthetic/ligature-fi-embedded-font/document.pdf",
        "synthetic/table-regular-grid/document.pdf",
    ] {
        let a = extract_ok(conformance(name));
        let runs = runs(&a);
        assert!(
            !runs.is_empty(),
            "{name} produced no runs at all, so `all()` below holds vacuously and this document \
             has quietly dropped out of the guarantee"
        );
        assert!(
            runs.iter().all(|r| !matches!(
                r.geometry,
                ethos_parser_core::GeometryPresence::Absent(
                    ethos_parser_core::GeometryAbsence::NoInkToMeasure
                )
            )),
            "{name} has no whitespace-only run, so nothing in it may change"
        );
        checked += 1;
    }
    assert_eq!(
        checked, 5,
        "five conformance documents carry this guarantee; {checked} were checked"
    );
}

// -------------------------------------------------------------------------------------------

/// **A box the document draws off the page is measured, and un-emittable — not a transform bug.**
///
/// `check_box_within_page` refuses an out-of-page box on the stated grounds that it *"means the
/// measurement or the coordinate transform is wrong"*. v1-S6.2 met that error from one direction —
/// a rectangle around whitespace — and answered it by not claiming a box. Six of the two hundred
/// DP-Bench documents meet it from the other: `01030000000029.pdf` sets
/// `9.9626 0 0 9.9626 -435.1181 674.3054 Tm` against `/MediaBox [0 0 510.236 737.008]`, and the
/// engine reported `x0 = -43512` — that number, correctly transformed and quantized. The
/// measurement was right and the document draws off-canvas, and each of the six produced **no
/// artifact at all**.
///
/// Both halves are asserted, for the reason the whitespace test asserts both: a repair that took
/// boxes away from text that IS on the page would be a different bug wearing this one's clothes.
#[test]
fn ink_the_document_draws_off_the_page_reports_why_rather_than_refusing_the_document() {
    let a = extract_ok(engine_fx("ink-past-the-media-box"));
    let r = runs(&a);
    assert_eq!(r.len(), 2);

    assert_eq!(r[0].text, "Off the left edge");
    assert_eq!(
        r[0].geometry,
        ethos_parser_core::GeometryPresence::Absent(
            ethos_parser_core::GeometryAbsence::MeasuredOffPage
        ),
        "the box was measured and the DOCUMENT put it off the page — which is neither \
         `not_reported_by_reader` (the reader did not fail) nor `no_ink_to_measure` (the run \
         draws glyphs)"
    );
    assert!(
        !r[0].geometry.is_declarable_limitation(),
        "the document made this choice, so it is not charged to this reader"
    );
    assert!(
        !r[0].geometry.is_groundable(),
        "no page-relative rectangle exists, so it cannot enter `ethos.grounding.v1`"
    );

    assert_eq!(r[1].text, "On the page");
    assert!(
        r[1].geometry.measured().is_some(),
        "the absence is per-run: content on the canvas still gets its box"
    );

    // And the document seals, which is the assertion that failed before the repair.
    let repr = ethos_parser_pdf::to_representation(&a, &Profile::default())
        .expect("a page that draws off-canvas still produces a representation");

    // Its off-page run starts off the page too, so it carries the finding, and the sentence
    // saying so is 0.57.0's — not the branch for a run whose origin is on the page.
    let declared = repr
        .payload()
        .assurance
        .limitations
        .iter()
        .find(|l| l.code == ethos_parser_core::codes::GEOMETRY_ABSENT_NOT_GROUNDABLE)
        .expect("the off-page run is not groundable, so the gap is declared");
    assert!(
        declared
            .detail
            .contains("its origin and an `off-page-text` finding"),
        "{}",
        declared.detail
    );
    assert!(
        !declared
            .detail
            .contains("have their origin inside the visible page"),
        "{}",
        declared.detail
    );
}

/// **Nothing is dropped and nothing is clamped — the run is still evidence.**
///
/// The two forbidden answers to an out-of-page box are the reason this variant exists rather than
/// either of them: clamping fabricates a coordinate the document does not contain, and dropping
/// the run is a silent erasure. What the artifact keeps is asserted here, because "we kept it" is
/// the whole claim and an absent box is the only thing that may be missing.
#[test]
fn an_off_page_run_keeps_its_text_its_origin_and_its_finding() {
    let a = extract_ok(engine_fx("ink-past-the-media-box"));
    let r = runs(&a);

    // Found BY its absence, not by index. The preservation claim is only about the run this
    // slice changed, and a test that reached for `r[0]` would keep passing if the absence
    // stopped being produced at all — a guard reading its own subject wrongly, which is the
    // v2-S13.1 defect.
    let off = r
        .iter()
        .find(|x| {
            x.geometry
                == ethos_parser_core::GeometryPresence::Absent(
                    ethos_parser_core::GeometryAbsence::MeasuredOffPage,
                )
        })
        .expect("the fixture has a run whose measured box the document draws off the page");

    assert_eq!(off.text, "Off the left edge");
    assert!(
        off.findings
            .contains(&ethos_parser_core::TextFinding::OffPage),
        "the engine already had a word for this content and raised it before deciding to \
         refuse the document over the box"
    );
    assert!(
        off.locator.origin_x < 0,
        "the origin is negative and is reported as measured, not nudged to zero: clamping \
         would fabricate a coordinate the document does not contain"
    );
    assert!(
        !r[1]
            .findings
            .contains(&ethos_parser_core::TextFinding::OffPage),
        "and the on-page run is not flagged, so the finding still means something"
    );
}

/// **The producer's containment test and the seal's are one invariant, not two spellings.**
///
/// `PageGeometry::contains` restates `check_box_within_page`. Two copies of one rule is exactly
/// what `docs/06-STEAL-REFUSE.md` warns goes stale, so the agreement is pinned rather than
/// assumed: every box this extractor still calls `Measured` must survive the seal, on every
/// fixture in the engine corpus at once. If `contains` were ever loosened relative to the seal,
/// some fixture here would stop producing an artifact and say so.
#[test]
fn every_measured_box_this_reader_emits_survives_the_seal() {
    let profile = Profile::default();
    let root = engine_fx("ink-past-the-media-box")
        .parent()
        .and_then(|p| p.parent())
        .expect("the engine fixture root is two hops up from a document")
        .to_path_buf();

    let mut checked = 0;
    let mut names: Vec<_> = std::fs::read_dir(&root)
        .unwrap_or_else(|e| panic!("engine fixture root {}: {e}", root.display()))
        .map(|d| d.expect("fixture dir").path())
        .collect();
    names.sort();
    for dir in names {
        let pdf = dir.join("document.pdf");
        if !pdf.is_file() {
            continue;
        }
        let Ok(doc) = Document::open(&pdf, &profile) else {
            continue;
        };
        let Ok(a) = ethos_parser_pdf::extract(&doc, &profile) else {
            continue;
        };
        ethos_parser_pdf::to_representation(&a, &profile)
            .unwrap_or_else(|e| panic!("{dir:?} extracted but would not seal: {e}"));
        checked += 1;
    }
    assert!(
        checked > 20,
        "the sweep must actually reach the corpus — it checked {checked}"
    );
}

// -------------------------------------------------------------------------------------------
// docs/22 §9 items 1 and 2: turned text
// -------------------------------------------------------------------------------------------

/// **A turned run's box lies along its own baseline, on the side its glyph tops point.**
///
/// Through 0.57.0 the box was built from the advance, which reads only `Tm.e` and scales it by the
/// CTM's length: text turned by its text matrix advanced 0 or less and was typed
/// `no_ink_to_measure`, the absence that says nothing was drawn, and text turned by its CTM got a
/// box laid along x. Each run is found by its text, so a reorder cannot make this pass.
#[test]
fn turned_text_gets_a_box_along_its_baseline() {
    let a = extract_ok(engine_fx("rotated-and-mirrored-text"));
    let r = runs(&a);
    assert_eq!(r.len(), 7);
    let run = |text: &str| {
        *r.iter()
            .find(|x| x.text == text)
            .unwrap_or_else(|| panic!("the fixture draws `{text}`"))
    };
    let rect = |text: &str| {
        let g = run(text).geometry;
        let b = g
            .measured()
            .unwrap_or_else(|| panic!("`{text}` should be measured, got {g:?}"));
        [b.x0(), b.y0(), b.x1(), b.y1()]
    };

    assert_eq!(
        rect("Upright"),
        [2000, 27138, 6200, 28248],
        "the control, as 0.57.0 had it"
    );
    assert_eq!(
        rect("Turned"),
        [3138, 20400, 4248, 24000],
        "up the page, tops toward -x"
    );
    assert_eq!(
        rect("Downward"),
        [7752, 6000, 8862, 10800],
        "down the page, tops toward +x"
    );
    assert_eq!(rect("Inverted"), [20200, 2752, 25000, 3862], "upside down");
    assert_eq!(
        rect("Mirrored"),
        [23200, 9138, 28000, 10248],
        "mirrored, tops still up"
    );
    assert_eq!(
        run("Diagonal").geometry,
        GeometryPresence::Absent(GeometryAbsence::NotAxisAligned),
        "45 degrees has no axis-aligned rectangle, and a bounding box would claim page it does \
         not cover"
    );
    assert_eq!(
        rect("Rolled"),
        [11138, 16400, 12248, 20000],
        "turned by the CTM rather than the text matrix, and turned all the same"
    );

    // `Turned` and `Rolled` are the same picture reached two ways, so their boxes differ by
    // exactly their origins.
    let (t, o) = (&run("Turned").locator, &run("Rolled").locator);
    let (dx, dy) = (o.origin_x - t.origin_x, o.origin_y - t.origin_y);
    let (bt, bo) = (rect("Turned"), rect("Rolled"));
    assert_eq!([bt[0] + dx, bt[1] + dy, bt[2] + dx, bt[3] + dy], bo);

    // Decision #61: the wire advance is the travel along the declared x where the run travels
    // along it. These all travel off it — up, down, backward, diagonally — so each keeps its
    // length along the text matrix's x before any rotation, the half docs/22 still leaves open.
    for (text, advance) in [
        ("Upright", 4200),
        ("Turned", 0),
        ("Downward", 0),
        ("Inverted", -4800),
        ("Mirrored", -4800),
        ("Diagonal", 3394),
        ("Rolled", 3600),
    ] {
        assert_eq!(run(text).locator.advance, Some(advance), "{text}");
    }
}

/// **A run along neither axis is counted, declared, and sealed** — not typed as a reader failure.
///
/// The seal refuses a document whose non-groundable nodes the geometry declaration does not
/// count, so an uncounted `NotAxisAligned` would cost the whole artifact. The grounding half —
/// six elements, the diagonal omitted — is asserted where the projection is reachable, in
/// `ethos-parser-cli`'s `grounding.rs`.
#[test]
fn an_off_axis_run_is_counted_and_declared() {
    let a = extract_ok(engine_fx("rotated-and-mirrored-text"));
    let diagonal = runs(&a)
        .into_iter()
        .find(|r| r.text == "Diagonal")
        .expect("the fixture draws `Diagonal`");
    assert!(!diagonal.geometry.is_declarable_limitation());
    assert!(!diagonal.geometry.is_groundable());

    let repr = ethos_parser_pdf::to_representation(&a, &Profile::default())
        .expect("a document with a run along neither axis still seals");
    let declared = repr
        .payload()
        .assurance
        .limitations
        .iter()
        .find(|l| l.code == ethos_parser_core::codes::GEOMETRY_ABSENT_NOT_GROUNDABLE)
        .expect("the diagonal run is not groundable, so the gap is declared");
    assert!(
        declared.detail.starts_with("1 of 7 text node(s)"),
        "{}",
        declared.detail
    );
    for expected in [
        "**Four reasons",
        "(v1-S6.2, v2.2-S3, 0.58.0)",
        "1 node(s) WERE measured and do not run along an axis",
        "`GeometryAbsence::NotAxisAligned` is the reason",
    ] {
        assert!(
            declared.detail.contains(expected),
            "missing `{expected}`: {}",
            declared.detail
        );
    }
}

// -------------------------------------------------------------------------------------------
// D4: the region reaches the wire
// -------------------------------------------------------------------------------------------

/// Every run's region, paired with its x origin, from a fixture's emitted representation.
fn regions_and_x(fixture: &str) -> Vec<(Option<u32>, i64)> {
    let a = extract_ok(engine_fx(fixture));
    let rep = ethos_parser_pdf::to_representation(&a, &Profile::default()).expect("projects");
    rep.payload()
        .nodes
        .iter()
        .filter_map(|n| match (&n.attributes, &n.native_locator) {
            (
                ethos_parser_core::NodeAttributes::TextRun(t),
                ethos_parser_core::NativeLocator::Pdf(p),
            ) => Some((t.region, p.origin_x)),
            _ => None,
        })
        .collect()
}

/// **A divided page carries the regions the cut made, on the artifact** (D4-S2).
///
/// `arrange_page` computes the regions and `reorder_page` carries them on the run; the third hop —
/// `represent.rs`'s `region: run.region` — puts them on the wire, and **nothing observed it**.
/// Replacing that expression with `region: None` compiled and passed the entire workspace suite:
/// D4's twenty-one in-module ordering tests assert on hand-constructed `RunGeometry` arrays and
/// never reach a representation, and no test in any crate read `TextRunAttributes::region`. A
/// feature shipped at 0.42.0 had one production line that no test could see.
///
/// **The column check is the load-bearing half.** Asserting only that a region is present passes a
/// mutant that emits `Some(1)` for every run, which is a field with no information in it. Two
/// columns must land in *different* regions, and `two-column-14-lines` draws its left column at
/// x=4000 and its right at x=24000, so the partition is checkable against geometry the fixture
/// states rather than against a number this test hardcodes.
#[test]
fn a_divided_page_carries_the_regions_the_cut_made() {
    let runs = regions_and_x("two-column-14-lines");
    assert!(!runs.is_empty(), "the fixture must produce runs");

    let mut xs_by_region: std::collections::BTreeMap<u32, Vec<i64>> = Default::default();
    for (region, x) in &runs {
        let r = region.expect("a page the cut divided gives every run a region");
        xs_by_region.entry(r).or_default().push(*x);
    }
    assert_eq!(
        xs_by_region.len(),
        2,
        "a two-column page is two regions, not {}: {xs_by_region:?}",
        xs_by_region.len()
    );

    // Column-major: every run of the first region sits left of every run of the second. This is
    // what a mutant emitting one constant region cannot satisfy.
    let (first, second) = (&xs_by_region[&1], &xs_by_region[&2]);
    assert!(
        first.iter().max() < second.iter().min(),
        "region 1 must be the left column and region 2 the right: {xs_by_region:?}"
    );
}

/// **A page the cut did not divide says so by absence** (D4-S2).
///
/// The other direction, and it is not redundant — though not for the reason first written here.
/// **Three mutants were run against both tests, and only the third separates them:**
///
/// | mutant | `a_divided_page…` | this test |
/// | --- | --- | --- |
/// | `region: None` — the one that survived the whole suite | **fails** | passes |
/// | `region: Some(1)` | **fails** | **fails** |
/// | `region: run.region.or(Some(1))` | passes | **fails** |
///
/// This comment claimed the second row was the discriminating case; it is not, because one
/// constant region collapses a two-column page to a single region and the divided test catches
/// that on its own. The third is the real one: a region correct wherever the cut divided and
/// invented everywhere else. **That is the mutant this test exists for**, and it is the shape a
/// plausible bug would actually take.
///
/// `16-D4-SCOPE.md` §4 is explicit that absent means *"the cut made no division here"*, so a region
/// on an undivided page is a claim the rule never made — `reading_order.rs` says the same at
/// `Regions::per_run`: *"One region means no division."*
#[test]
fn an_undivided_page_carries_no_region() {
    let runs = regions_and_x("markdown-two-blocks");
    assert!(!runs.is_empty(), "the fixture must produce runs");
    let present: Vec<_> = runs.iter().filter(|(r, _)| r.is_some()).collect();
    assert!(
        present.is_empty(),
        "an undivided page must carry no region at all, found {present:?}"
    );
}

// -------------------------------------------------------------------------------------------
// The block cut: the two hops that carry `block` to the wire
// -------------------------------------------------------------------------------------------

/// Every run's `block` from the extract, in reading order, with the run's id and text.
fn extract_blocks(fixture: &str) -> Vec<(ethos_parser_core::NodeId, String, Option<u32>)> {
    let a = extract_ok(engine_fx(fixture));
    runs(&a)
        .iter()
        .map(|r| (r.id.clone(), r.text.clone(), r.block))
        .collect()
}

/// Every run's `block` from the emitted representation, with its node id, in node order.
fn representation_blocks(fixture: &str) -> Vec<(ethos_parser_core::NodeId, Option<u32>)> {
    let a = extract_ok(engine_fx(fixture));
    let rep = ethos_parser_pdf::to_representation(&a, &Profile::default()).expect("projects");
    rep.payload()
        .nodes
        .iter()
        .filter_map(|n| match &n.attributes {
            ethos_parser_core::NodeAttributes::TextRun(t) => Some((n.id.clone(), t.block)),
            _ => None,
        })
        .collect()
}

/// The partition `leading-gap-two-blocks` is authored to produce: three runs, then three.
const LEADING_GAP_BLOCKS: [Option<u32>; 6] = [Some(1), Some(1), Some(1), Some(2), Some(2), Some(2)];

/// **A wide gap opens a second block, and the extract says which runs are in it** — the first
/// hop, `extract.rs`'s call to `crate::blocks::subdivide`.
///
/// `leading-gap-two-blocks` is authored against `blocks.rs`'s own constants: six single-run
/// lines at baselines 2000, 3400, 4800, 7600, 9000 and 10400 centipoints, so the band's modal
/// leading is 1400, the threshold is 8/5 × 1400 = 2240, and the one 2800 gap is the only cut. The
/// expected partition is arithmetic the fixture states rather than a number this test hardcodes.
///
/// Both lists are asserted. Deleting the `subdivide` call, or zipping its result against the
/// wrong list, leaves every `block` `None`; the texts pin that the reading order is the top-to-
/// bottom order the partition is stated in, so a block numbered on the wrong axis cannot pass by
/// coincidence.
#[test]
fn a_wide_gap_opens_a_second_block_and_the_extract_places_three_runs_in_each() {
    let got = extract_blocks("leading-gap-two-blocks");
    let texts: Vec<&str> = got.iter().map(|(_, t, _)| t.as_str()).collect();
    assert_eq!(
        texts,
        vec![
            "Water finds its level",
            "and stone keeps its shape",
            "through the long season",
            "Wind moves the grass",
            "and light moves the shade",
            "across the open field",
        ],
        "six single-run lines, top to bottom"
    );
    let blocks: Vec<Option<u32>> = got.iter().map(|(_, _, b)| *b).collect();
    assert_eq!(
        blocks,
        LEADING_GAP_BLOCKS.to_vec(),
        "the 2800 gap between the third and fourth baselines is the one cut: {got:?}"
    );
}

/// **The representation carries the block the extract set, on every run** — the second hop,
/// `represent.rs`'s `block: run.block`.
///
/// One production line, and until this test nothing observed it. `region`'s hop was found the
/// same way at D4-S2 (`a_divided_page_carries_the_regions_the_cut_made` above): replacing that
/// expression with `None` compiled and passed the entire workspace suite. So both halves are
/// asserted here — the value on the wire equals the extract's for the same node id, and those
/// values are the fixture's own partition.
///
/// **Five mutants were run against the three block tests, and each is caught:**
///
/// | mutant | extract test | this test | declined test |
/// | --- | --- | --- | --- |
/// | `represent.rs` `block: None` | passes | **fails** | passes |
/// | `represent.rs` `block: Some(1)` | passes | **fails** | **fails** |
/// | `represent.rs` `block: run.region` — a copy of the line above it, `None` on a single-column page | passes | **fails** | passes |
/// | `represent.rs` `block: run.block.or(Some(1))` | passes | passes | **fails** |
/// | `extract.rs` `run.block` never assigned | **fails** | **fails** | passes |
///
/// The second half of this test is what catches the fifth row: with nothing assigned, the wire
/// equals the extract at `None` on every run, and only the partition check says that is wrong.
#[test]
fn the_representation_carries_the_block_the_extract_set_on_every_run() {
    let from_extract = extract_blocks("leading-gap-two-blocks");
    let on_wire = representation_blocks("leading-gap-two-blocks");
    assert_eq!(on_wire.len(), from_extract.len(), "one node per run");
    for ((id, text, extracted), (node, wired)) in from_extract.iter().zip(&on_wire) {
        assert_eq!(id, node, "the node list is the run list, in order");
        assert_eq!(
            wired, extracted,
            "{id:?} ({text:?}) must reach the wire with the block the cut gave it"
        );
    }
    let blocks: Vec<Option<u32>> = on_wire.iter().map(|(_, b)| *b).collect();
    assert_eq!(
        blocks,
        LEADING_GAP_BLOCKS.to_vec(),
        "and those are the fixture's own two blocks, not a constant"
    );
}

/// **A page the rule declined carries no block on either hop, and that is the common case.**
///
/// `markdown-two-blocks` is two runs, 60 points apart, on a page the vertical cut does not divide.
/// Two lines are one gap; that gap is its own modal leading, and a gap never clears 1.6 times
/// itself, so `subdivide` returns the empty vector — the region contract — and `block` stays
/// `None` on both runs, through `extract.rs`'s `zip`, which does no work on an empty list, and
/// through `represent.rs`. This is the mutant the two positive tests cannot see — the fourth row
/// of the table above: `block: run.block.or(Some(1))` is right wherever the rule cut and invented
/// everywhere else, which is the shape a plausible bug takes, and measured, it fails only here.
/// `TextRunAttributes::block`'s rustdoc says absence is the ordinary state, not a corner; this is
/// the test that keeps it one.
#[test]
fn a_page_the_rule_declined_carries_no_block_on_either_hop() {
    let from_extract = extract_blocks("markdown-two-blocks");
    assert_eq!(from_extract.len(), 2, "the fixture is two runs");
    assert!(
        from_extract.iter().all(|(_, _, b)| b.is_none()),
        "two lines are one gap, which cannot clear 1.6x itself: {from_extract:?}"
    );
    let on_wire = representation_blocks("markdown-two-blocks");
    assert_eq!(on_wire.len(), 2, "one node per run");
    assert!(
        on_wire.iter().all(|(_, b)| b.is_none()),
        "absent on the wire too — not `Some(1)` for a page with one block: {on_wire:?}"
    );
}

// -------------------------------------------------------------------------------------------
// A page lopdf would read in part, or panic on, is refused by name
// -------------------------------------------------------------------------------------------

/// How the replacement content stream is written: as it stands, or through a deflater that
/// returns the stream bytes — whole, cut, or with a wrong check.
type Deflater = fn(&[u8]) -> Vec<u8>;

/// `measured-ink-box`'s one page with its content replaced: `content` as one stream, deflated
/// when `deflate` returns the stream bytes to write.
fn with_content(content: &[u8], deflate: Option<Deflater>) -> Vec<u8> {
    fixture_with_content("measured-ink-box", content, deflate)
}

/// [`with_content`], on engine fixture `name`'s one page.
fn fixture_with_content(name: &str, content: &[u8], deflate: Option<Deflater>) -> Vec<u8> {
    let original = std::fs::read(engine_fx(name)).expect("fixture readable");
    let mut doc = lopdf::Document::load_mem(&original).expect("lopdf loads");
    let page = doc.get_pages()[&1];
    let mut dict = lopdf::Dictionary::new();
    let bytes = match deflate {
        Some(deflate) => {
            dict.set("Filter", "FlateDecode");
            deflate(content)
        }
        None => content.to_vec(),
    };
    let stream = doc.add_object(lopdf::Stream::new(dict, bytes));
    doc.get_dictionary_mut(page)
        .expect("the page")
        .set("Contents", lopdf::Object::Reference(stream));
    let mut out = Vec::new();
    doc.save_to(&mut out).expect("saves");
    out
}

const MEASURED: &[u8] = b"BT /F1 24 Tf 72 72 Td (Measured) Tj ET\n";

fn zlib(bytes: &[u8]) -> Vec<u8> {
    use std::io::Write;
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    z.write_all(bytes).expect("in memory");
    z.finish().expect("in memory")
}

fn extracted(bytes: &[u8]) -> Result<ExtractArtifact, ethos_parser_core::EngineError> {
    let profile = Profile::default();
    let doc = Document::open_bytes(bytes, &profile).expect("the document opens");
    ethos_parser_pdf::extract(&doc, &profile)
}

/// **An inline image `lopdf` panics on is refused by name, and `classify` refuses it the same
/// way.** `lopdf` 0.44.0's inline-image parser unwraps a colour-space lookup, so an image that
/// names neither `/CS` nor `/IM true` panics inside `Content::decode`, and the release profile's
/// `panic = "abort"` would end the process — an MCP server with it. The tokeniser refuses the
/// shape before `lopdf` sees it. Classify read the refused page as zero tallies until review
/// 2026-09-26; it gives extract's refusal now.
#[test]
fn an_inline_image_lopdf_panics_on_is_refused_by_name() {
    let mut content = MEASURED.to_vec();
    content.extend_from_slice(b"q BI /W 8 /H 1 /BPC 1 ID \xaa EI Q\n");
    let bytes = with_content(&content, None);

    let e = extracted(&bytes).expect_err("refused, not read and not a panic");
    assert_eq!(e.code(), "unsupported", "{e}");
    let message = e.to_string();
    assert!(
        message.starts_with("unsupported content stream tokeniser: page 1: byte "),
        "{message}"
    );
    assert!(
        message.contains("neither a colour space nor /IM true"),
        "{message}"
    );

    let profile = Profile::default();
    let doc = Document::open_bytes(&bytes, &profile).expect("opens");
    let c = ethos_parser_pdf::classify(&doc, &profile).expect_err("refused, not a panic");
    assert_eq!(c, e, "extract's own refusal");
}

/// **A tail `lopdf` would drop is refused by name.** Its decoder stops at the first operation it
/// cannot parse and returns what came before as the whole page: here the extract would carry
/// `Measured` and never `lost`, and nothing on the artifact would say a word was missing.
#[test]
fn a_tail_lopdf_would_drop_is_refused_by_name() {
    let mut content = MEASURED.to_vec();
    content.extend_from_slice(b") BT /F1 24 Tf 72 144 Td (lost) Tj ET\n");
    let lenient = lopdf::content::Content::decode(&content).expect("lopdf decodes leniently");
    assert_eq!(
        lenient.operations.len(),
        5,
        "lopdf keeps the first line's five operations and drops the second line without a word"
    );

    let e = extracted(&with_content(&content, None)).expect_err("refused, not read in part");
    assert_eq!(e.code(), "unsupported", "{e}");
    let message = e.to_string();
    assert!(
        message.starts_with("unsupported content stream tokeniser: page 1: byte "),
        "{message}"
    );
    assert!(message.contains("drops the remaining"), "{message}");
}

/// **A content stream `lopdf` did not load is refused by name.** Its lenient loader drops an
/// object whose bytes do not parse, and the page loop skipped the reference that no longer
/// resolved: one stray `)` in the stream's dictionary read as a blank page, `complete`. A
/// reference the cross-reference table never listed is null (§7.3.10), and still draws nothing.
/// Since review 2026-09-26 the open refuses the lost object, before the page loop reads it.
#[test]
fn a_content_stream_lopdf_did_not_load_is_refused_by_name() {
    let page = |contents: &str, stream_dict: &str| {
        pdf_from_objects(&[
            b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
            format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 144] /Contents {contents} >>")
                .into_bytes(),
            format!("<< /Length 3 {stream_dict}>>\nstream\nq Q\nendstream").into_bytes(),
        ])
    };
    let dropped = page("4 0 R", "/X ) ");
    assert!(
        lopdf::Document::load_mem(&dropped)
            .expect("lopdf loads the rest")
            .get_object((4, 0))
            .is_err(),
        "the control: lopdf dropped the stream at load, without a word"
    );

    let e = Document::open_bytes(&dropped, &Profile::default())
        .expect_err("refused, not read as a blank page");
    assert_eq!(e.code(), "malformed", "{e}");
    assert!(
        e.to_string()
            .starts_with("malformed pdf object: object 4 0 R is in use"),
        "{e}"
    );

    extracted(&page("[4 0 R 5 0 R]", "")).expect("an object nothing defines is null");
}

/// **A `/Contents` entry the table does not list at that generation, or an explicit `null`, draws
/// nothing** (review 2026-09-26). PDF 32000-1 §7.3.10 reads both as null, and v0.61.0 read
/// both; the check above compared object numbers alone and did not take a loaded `null` for one,
/// so it refused each page as unreadable.
#[test]
fn a_contents_entry_that_is_null_draws_nothing() {
    for other in ["4 1 R", "5 0 R"] {
        let bytes = pdf_from_objects(&[
            b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 144] /Resources << /Font \
                 << /F1 6 0 R >> >> /Contents [4 0 R {other}] >>"
            )
            .into_bytes(),
            [
                format!("<< /Length {} >>\nstream\n", MEASURED.len()).as_bytes(),
                MEASURED,
                b"endstream",
            ]
            .concat(),
            b"null".to_vec(),
            b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
        ]);
        let a = extracted(&bytes).unwrap_or_else(|e| panic!("{other}: {e}"));
        assert_eq!(
            runs(&a).iter().map(|r| r.text.as_str()).collect::<Vec<_>>(),
            ["Measured"],
            "{other}"
        );
    }
}

/// **A cross-reference row in use at offset 0 names no object, and a reference to it is null**
/// (ParseBench 2026-10-03). Quartz PDFContext writes such rows for objects it numbered and never
/// wrote; byte 0 is `%PDF-`, so nothing was lost, and qpdf and pdf.js read the reference as null.
/// The check below refused 256 of ParseBench's 506 text documents on it.
#[test]
fn a_row_in_use_at_offset_zero_is_null() {
    let mut bytes = pdf_from_objects(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 144] /Resources << /Font \
          << /F1 6 0 R >> >> /Contents [4 0 R 5 0 R] >>"
            .to_vec(),
        [
            format!("<< /Length {} >>\nstream\n", MEASURED.len()).as_bytes(),
            MEASURED,
            b"endstream",
        ]
        .concat(),
        b"null".to_vec(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
    ]);
    // Object 5's body stays in the file; its row no longer points at it.
    let at = bytes
        .windows(8)
        .position(|w| w == b"5 0 obj\n")
        .expect("object 5");
    let row = format!("{at:010} 00000 n \n");
    let row_at = bytes
        .windows(row.len())
        .position(|w| w == row.as_bytes())
        .expect("object 5's row");
    bytes[row_at..row_at + 10].copy_from_slice(b"0000000000");

    let a = extracted(&bytes).expect("a row at offset 0 is null");
    assert_eq!(
        runs(&a).iter().map(|r| r.text.as_str()).collect::<Vec<_>>(),
        ["Measured"]
    );
}

/// **An object `lopdf` did not load is refused at open, whatever would read it** (review
/// 2026-09-26). The check above guarded `/Contents` alone: an annotation or a `/ToUnicode` lost
/// to one stray `)` vanished without a word, and an image whose `/Length` names no object loaded
/// with no data — each in an artifact marked `complete`, and in what `tag` and `overlay` wrote.
#[test]
fn an_object_lopdf_did_not_load_is_refused_at_open() {
    let stream = |dict: &str, data: &str| {
        format!(
            "<< /Length {} {dict}>>\nstream\n{data}\nendstream",
            data.len()
        )
        .into_bytes()
    };
    let cases: [(&str, Vec<Vec<u8>>, &str); 3] = [
        (
            "/Annots [4 0 R]",
            vec![
                b"<< /Type /Annot /Subtype /Text /Rect [0 0 9 9] /Contents (note) /X ) >>".to_vec(),
            ],
            "object 4 0 R is in use in the cross-reference table and did not load",
        ),
        (
            "/Resources << /Font << /F1 4 0 R >> >> /Contents 6 0 R",
            vec![
                b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /ToUnicode 5 0 R >>".to_vec(),
                stream("/X ) ", "begincmap endcmap"),
                stream("", "BT /F1 24 Tf 72 72 Td (ABC) Tj ET"),
            ],
            "object 5 0 R is in use in the cross-reference table and did not load",
        ),
        (
            "/Resources << /XObject << /Im1 4 0 R >> >> /Contents 5 0 R",
            vec![
                b"<< /Type /XObject /Subtype /Image /Width 1 /Height 1 /ColorSpace /DeviceGray \
                  /BitsPerComponent 8 /Length 99 0 R >>\nstream\n\x80\nendstream"
                    .to_vec(),
                stream("", "q 9 0 0 9 0 0 cm /Im1 Do Q"),
            ],
            "object 4 0 R is a stream whose /Length does not resolve",
        ),
    ];
    for (page, rest, refusal) in cases {
        let mut objects = vec![
            b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
            format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 144] {page} >>").into_bytes(),
        ];
        objects.extend(rest);
        let bytes = pdf_from_objects(&objects);
        lopdf::Document::load_mem(&bytes).expect("the control: lopdf loads it without a word");

        let e = Document::open_bytes(&bytes, &Profile::default()).expect_err(refusal);
        assert_eq!(e.code(), "malformed", "{e}");
        assert!(e.to_string().contains(refusal), "{e}");
    }
}

/// **A `/W` entry `lopdf` would allocate is refused before `lopdf` reads the file** (review
/// 2026-09-26). `lopdf` zero-allocates a cross-reference stream's field widths before reading
/// the stream, so `/W [70368744177664 4 2]` asked for 64 TiB, the failed allocation aborted the
/// process, and `extract`, `classify` and an MCP session died with exit 134.
#[test]
fn a_w_entry_lopdf_would_allocate_is_refused_before_it_reads_the_file() {
    // `/#57` is `/W` to `lopdf`'s name parser.
    for name in ["/W", "/#57"] {
        let bytes = format!(
            "%PDF-1.7\n1 0 obj\n<< {name} [70368744177664 4 2] /Size 1 /Length 0 >>\nstream\n\n\
             endstream\nendobj\nstartxref\n9\n%%EOF\n"
        )
        .into_bytes();
        let e = Document::open_bytes(&bytes, &Profile::default()).expect_err(name);
        assert_eq!(e.code(), "resource_limit", "{e}");
        assert!(
            e.to_string().contains("/W entry 70368744177664 at byte"),
            "{e}"
        );
    }
}

/// **A document's `ToUnicode` CMaps share one ceiling, and crossing it refuses the document ahead
/// of any page's own error** (review 2026-09-26). Page 2's CMap sits at the ceiling and page
/// 3's holds one mapping more, in another stream, so together they cross it whichever runs first;
/// page 1 names a font that does not resolve. Pages run in parallel, so without the precedence the
/// error reported would depend on which of pages 2 and 3 got there second.
#[test]
fn a_documents_tounicode_ceiling_refuses_it_ahead_of_any_page_error() {
    let cmap = |rows: String| {
        let body = format!("begincmap\nbeginbfrange\n{rows}endbfrange\nendcmap");
        format!("<< /Length {} >>\nstream\n{body}\nendstream", body.len()).into_bytes()
    };
    let font = |tounicode: u32| {
        format!(
            "<< /Type /Font /Subtype /Type0 /BaseFont /X /Encoding /Identity-H \
             /DescendantFonts [7 0 R] /ToUnicode {tounicode} 0 R >>"
        )
        .into_bytes()
    };
    let page = |font: &str| {
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 144] \
             /Resources << /Font << /F0 {font} >> >> /Contents 6 0 R >>"
        )
        .into_bytes()
    };
    let objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R 4 0 R 5 0 R] /Count 3 >>".to_vec(),
        page("99 0 R"),
        page("8 0 R"),
        page("9 0 R"),
        b"<< /Length 0 >>\nstream\n\nendstream".to_vec(),
        b"<< /Type /Font /Subtype /CIDFontType2 /BaseFont /X /CIDSystemInfo << /Registry (Adobe) \
          /Ordering (Identity) /Supplement 0 >> /DW 500 >>"
            .to_vec(),
        font(10),
        font(11),
        cmap(
            (0..16)
                .map(|k| format!("<{k:04X}0000> <{k:04X}FFFF> <E000>\n"))
                .collect(),
        ),
        cmap("<00100000> <00100000> <0041>\n".into()),
    ];
    let e = extracted(&pdf_from_objects(&objects)).expect_err("refused");
    assert_eq!(e.code(), "resource_limit", "{e}");
    assert!(
        e.to_string().contains("ToUnicode mappings per document"),
        "{e}"
    );
}

/// **An object a later revision deleted is refused, not read as live** (review 2026-09-26).
/// An update deletes an object with a free entry in its newer cross-reference section, and `lopdf`
/// records no free entry, so the older section's entry loaded the deleted annotation: its text
/// reached the artifact, and `tag` and `overlay` drew it again. The update deletes it here as a
/// table and as a cross-reference stream. A third revision that reuses the freed number still
/// opens. White space or a comment about the trailer, which `lopdf` reads past, hides no deletion,
/// and neither does an `/XRefStm` that lists the object the same table frees, which MuPDF repeats
/// from an older trailer, or a row of a generation no reference can name (decision #207).
#[test]
fn an_object_a_later_revision_deleted_is_refused_not_read_as_live() {
    let first = pdf_from_objects(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 144] /Annots [4 0 R] >>".to_vec(),
        b"<< /Type /Annot /Subtype /Text /Rect [0 0 9 9] /Contents (deleted remark) >>".to_vec(),
    ]);
    let text = String::from_utf8_lossy(&first).into_owned();
    let prev = text
        .rsplit("startxref\n")
        .next()
        .and_then(|t| t.lines().next())
        .expect("the first revision's startxref")
        .to_string();
    let annotation = text.find("4 0 obj").expect("object 4");
    let open = |bytes: &[u8]| Document::open_bytes(bytes, &Profile::default());
    let free_four = "xref\n0 1\n0000000000 65535 f \n4 1\n0000000000 00001 f \n";

    // One `/W [1 4 2]` entry, and a cross-reference stream, object 5, for objects 4 and 5.
    let row = |kind: u8, field: usize, generation: u8| {
        let mut r = vec![kind];
        r.extend_from_slice(&u32::try_from(field).expect("fits").to_be_bytes());
        r.extend_from_slice(&[0, generation]);
        r
    };
    let xref_stream = |bytes: &mut Vec<u8>, up_to_four: Vec<u8>, keys: &str| {
        let at = bytes.len();
        let mut data = up_to_four;
        data.extend(row(1, at, 0));
        bytes.extend_from_slice(
            format!(
                "5 0 obj\n<< /Type /XRef /Size 6 /W [1 4 2] /Length {}{keys} >>\n\
                 stream\n",
                data.len()
            )
            .as_bytes(),
        );
        bytes.extend_from_slice(&data);
        bytes.extend_from_slice(b"\nendstream\nendobj\n");
        at
    };

    let freed_at = first.len();
    let deleted = |before: &str, inside: &str, behind: &str| {
        let update = format!(
            "{free_four}{before}trailer{before}\n<< /Size 5 /Root 1 0 R {inside}/Prev {prev} >>\n\
             {behind}startxref\n{freed_at}\n%%EOF\n"
        );
        [first.as_slice(), update.as_bytes()].concat()
    };
    let table = deleted("", "", "");
    // A stream that frees it, by an `/Index` and by a row for every number from 0.
    let stream = |up_to_four: Vec<u8>, index: &str| {
        let mut stream = first.clone();
        let keys = format!(" {index}/Root 1 0 R /Prev {prev}");
        let at = xref_stream(&mut stream, up_to_four, &keys);
        stream.extend_from_slice(format!("startxref\n{at}\n%%EOF\n").as_bytes());
        stream
    };
    let every = (0..5).flat_map(|n| match text.find(&format!("\n{n} 0 obj")) {
        Some(at) if n < 4 => row(1, at + 1, 0),
        _ => row(0, 0, 1),
    });
    let unnameable = String::from_utf8(table.clone())
        .expect("text")
        .replace("0000000000 00001 f", "0000000009 65536 n")
        .into_bytes();
    let mut hybrid = first.clone();
    let hidden = xref_stream(&mut hybrid, row(1, annotation, 0), " /Index [4 2]");
    let at = hybrid.len();
    hybrid.extend_from_slice(
        format!(
            "{free_four}trailer\n<< /Size 6 /Root 1 0 R /Prev {prev} /XRefStm {hidden} >>\n\
             startxref\n{at}\n%%EOF\n"
        )
        .as_bytes(),
    );
    for (shape, bytes) in [
        ("table", &table),
        ("a table, its /XRefStm naming the object", &hybrid),
        ("stream", &stream(row(0, 0, 1), "/Index [4 2] ")),
        ("a stream of no /Index", &stream(every.collect(), "")),
        ("a generation no reference can name", &unnameable),
        ("a blank line before the trailer", &deleted("\n", "", "")),
        (
            "a comment before it",
            &deleted("% made by a tool\n", "", ""),
        ),
        ("a comment in it", &deleted("", "% >> trailer\n", "")),
        ("a comment behind it", &deleted("", "", "%a-tool 5.5 >>\n")),
    ] {
        lopdf::Document::load_mem(bytes).expect("the control: lopdf loads it without a word");
        let e = open(bytes).expect_err(shape);
        assert_eq!(e.code(), "malformed", "{shape}: {e}");
        assert!(
            e.to_string()
                .contains("object 4 0 R was deleted by a later revision"),
            "{shape}: {e}"
        );
    }

    // A third revision reuses the number the second freed: the newest word on object 4 wins.
    let mut reused = table.clone();
    let four = reused.len();
    reused.extend_from_slice(
        b"4 1 obj\n<< /Type /Annot /Subtype /Text /Rect [0 0 9 9] /Contents (new) >>\nendobj\n",
    );
    let at = reused.len();
    reused.extend_from_slice(
        format!(
            "xref\n0 1\n0000000000 65535 f \n4 1\n{four:010} 00001 n \ntrailer\n\
             << /Size 5 /Root 1 0 R /Prev {freed_at} >>\nstartxref\n{at}\n%%EOF\n"
        )
        .as_bytes(),
    );
    open(&reused).expect("the number is in use again");
    // And where `lopdf` has to load the file again: the generation is kept.
    let (hybrid, _) = with_hybrid_revision(reused, 6, "null", true);
    open(&with_revision(hybrid, "", "")).expect("object 4 1 R is in use");
}

/// `bytes` and one more revision, whose table holds `rows` and whose trailer holds `keys`.
fn with_revision(mut bytes: Vec<u8>, rows: &str, keys: &str) -> Vec<u8> {
    let text = String::from_utf8_lossy(&bytes).into_owned();
    let prev = text.rsplit("startxref\n").next().expect("a startxref");
    let prev = prev.lines().next().expect("its offset");
    let at = bytes.len();
    bytes.extend_from_slice(
        format!(
            "xref\n0 1\n0000000000 65535 f \n{rows}trailer\n<< /Size 10 /Root 1 0 R /Prev {prev} \
             {keys}>>\nstartxref\n{at}\n%%EOF\n"
        )
        .as_bytes(),
    );
    bytes
}

/// `bytes` and one more revision, which writes object `number` again.
fn with_object(mut bytes: Vec<u8>, number: u32, object: &str, keys: &str) -> Vec<u8> {
    let row = format!("{number} 1\n{:010} 00000 n \n", bytes.len());
    bytes.extend_from_slice(format!("{number} 0 obj\n{object}\nendobj\n").as_bytes());
    with_revision(bytes, &row, keys)
}

/// `bytes` and a hybrid revision: object stream 8 holding object `number`, cross-reference stream
/// 9 listing both, or the stream alone where not `listed`, and a table that names neither. With it
/// the trailer key that names stream 9.
fn with_hybrid_revision(
    mut bytes: Vec<u8>,
    number: u32,
    object: &str,
    listed: bool,
) -> (Vec<u8>, String) {
    let held = format!("{number} 0 {object}");
    let first = held.len() - object.len();
    let container = bytes.len();
    bytes.extend_from_slice(
        format!(
            "8 0 obj\n<< /Type /ObjStm /N 1 /First {first} /Length {} >>\nstream\n{held}\nendstream\n\
             endobj\n",
            held.len()
        )
        .as_bytes(),
    );
    let stream = bytes.len();
    let at = u32::try_from(container).expect("fits").to_be_bytes();
    let mut rows = [&[1], at.as_slice(), &[0, 0]].concat();
    let mut index = "8 1".to_string();
    if listed {
        rows.extend_from_slice(&[2, 0, 0, 0, 8, 0, 0]);
        index = format!("8 1 {number} 1");
    }
    bytes.extend_from_slice(
        format!(
            "9 0 obj\n<< /Type /XRef /Size 10 /W [1 4 2] /Index [{index}] /Length {} >>\nstream\n",
            rows.len()
        )
        .as_bytes(),
    );
    bytes.extend_from_slice(&rows);
    bytes.extend_from_slice(b"\nendstream\nendobj\n");
    let key = format!("/XRefStm {stream} ");
    (with_revision(bytes, "", &key), key)
}

/// **What an earlier hybrid revision stores is read, and the newest word on it wins** (decision
/// #207). A hybrid file's trailer names, in `/XRefStm`, a stream that lists the objects older
/// readers are not to see (PDF 32000-1 §7.5.8.4). `lopdf` reads the newest section's stream alone,
/// so signing or editing a file Word saved hid them: a note vanished without a word, an older
/// revision's text stood for it, or a lost `/StructTreeRoot` refused the file. What object streams
/// hold and no section lists is read no more, and a section that cannot be followed is refused.
#[test]
fn what_an_earlier_hybrid_revision_stores_is_read() {
    let note = |text: &str| {
        format!("<< /Type /Annot /Subtype /Text /Rect [0 0 9 9] /Contents ({text}) >>")
    };
    // Object 4 in the first revision: free, as Word writes a hidden object, or an older note. The
    // page's content, object 5, states its length in object 6, which is there or free.
    let first = |four: Option<&str>, length: bool| {
        let bytes = pdf_from_objects(&[
            b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 144] /Annots [4 0 R] /Contents 5 0 R \
              /Resources << /Font << /F1 7 0 R >> >> >>"
                .to_vec(),
            note(four.unwrap_or_default()).into_bytes(),
            b"<< /Length 6 0 R >>\nstream\nBT /F1 24 Tf 72 72 Td (Body) Tj ET\nendstream".to_vec(),
            b"34".to_vec(),
            b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
        ]);
        let mut text = String::from_utf8(bytes).expect("text");
        for (number, there) in [(4, four.is_some()), (6, length)] {
            let at = text.find(&format!("{number} 0 obj")).expect("the object");
            if !there {
                let row = format!("{at:010} 00000 n ");
                text = text.replace(&row, "0000000000 65535 f ");
            }
        }
        text.into_bytes()
    };
    let hybrid = |bytes, text: &str, listed| with_hybrid_revision(bytes, 4, &note(text), listed);
    let later = |bytes: &[u8]| with_revision(bytes.to_vec(), "", "");
    let notes = |bytes: &[u8]| {
        let a = extracted(bytes).expect("reads");
        assert_eq!(runs(&a)[0].text, "Body");
        let json = serde_json::to_string(&a).expect("serialises");
        ["stored", "older"].map(|text| json.contains(&format!("the {text} note")))
    };

    // What the newest trailer may hold: a key that says how a stream is written, and a string of
    // escaped parentheses, nested deeper than `lopdf` reads were they written bare.
    let nested = format!("/X ({}{}) ", "\\(".repeat(120), "\\)".repeat(120));
    for (shape, four) in [("free", None), ("an older note", Some("the older note"))] {
        let (bytes, _) = hybrid(first(four, true), "the stored note", true);
        assert_eq!(notes(&bytes), [true, false], "{shape}, hybrid newest");
        for keys in ["", "/Filter /FlateDecode ", &nested] {
            let later = with_revision(bytes.clone(), "", keys);
            assert_eq!(notes(&later), [true, false], "{shape}, one after: {keys}");
        }
    }
    // Object stream 8 written again under its own number, and read again with what it holds.
    let (bytes, _) = hybrid(first(None, true), "the older note", true);
    let (bytes, _) = hybrid(bytes, "the stored note", true);
    assert_eq!(notes(&later(&bytes)), [true, false], "rewritten");
    // A later update writes the note again, and one after it repeats the key: what that stream
    // lists is the newest word, as qpdf, MuPDF, pdfium and pdf.js read it.
    let (bytes, key) = hybrid(first(None, true), "the older note", true);
    let written = with_object(bytes.clone(), 4, &note("the stored note"), "");
    assert_eq!(notes(&written), [true, false], "written again");
    let repeated = with_revision(written, "", &key);
    assert_eq!(notes(&repeated), [false, true], "and the key repeated");
    // An older section lists the note in an object stream of its own, which `lopdf` takes first.
    let older = object_stream(10, 4, &format!("4 0 {}", note("the older note")), "");
    let bytes = with_rows("/Annots [4 0 R]", &older, &[(10, 0)], &[(4, 10)]);
    let (bytes, _) = hybrid(bytes, "the stored note", true);
    let json = serde_json::to_string(&extracted(&bytes).expect("reads")).expect("serialises");
    assert!(json.contains("the stored note") && !json.contains("the older note"));
    // Held and listed by no section: undefined.
    let (bytes, _) = hybrid(first(None, true), "the older note", false);
    assert_eq!(notes(&bytes), [false, false], "unlisted");
    // The length of a stream the first table lists, stored where `lopdf` did not look.
    let (bytes, _) = with_hybrid_revision(first(None, false), 6, "34", true);
    assert_eq!(notes(&later(&bytes)), [false, false], "its length");

    let refused = |bytes: &[u8], why: &str| {
        let e = Document::open_bytes(bytes, &Profile::default()).expect_err(why);
        assert!(e.to_string().contains(why), "{e}");
    };
    let (unlisted, _) = with_hybrid_revision(first(None, false), 6, "9999999", false);
    refused(
        &unlisted,
        "object 5 0 R is a stream whose /Length does not resolve",
    );
    // The newer copy does not parse, and an object stream still holds the older one.
    for listed in [true, false] {
        let (bytes, _) = hybrid(first(None, true), "the older note", listed);
        refused(
            &with_object(bytes, 4, "<< /Contents <4G> >>", ""),
            "object 4 0 R is in use in the cross-reference table and did not load",
        );
    }
    // A later table frees the note and repeats the key that names the stream listing it.
    let (bytes, key) = hybrid(first(None, true), "the stored note", true);
    refused(
        &with_revision(bytes.clone(), "4 1\n0000000000 00001 f \n", &key),
        "object 4 0 R was deleted by a later revision",
    );
    for key in [
        "/XRefStm 7 ",
        "/XRefStm 9.5 ",
        "/XRefStm (9) ",
        "/Prev 9.5 ",
    ] {
        let bytes = with_revision(bytes.clone(), "", key);
        refused(&with_revision(bytes, "", ""), "was not read");
    }
    // A stream of fewer rows than it says.
    let at = bytes.windows(7).position(|w| w == b"8 1 4 1");
    let mut short = bytes.clone();
    short[at.expect("its /Index") + 6] = b'9';
    refused(&with_revision(short, "", ""), "the section at byte");
    // The newest trailer names the catalog.
    refused(&with_revision(bytes, "", "/Root 9 0 R "), "/Pages");
}

/// **A `/Length` that leads nowhere is refused, not followed until the stack overflows** (decision
/// #208). `lopdf` resolves an indirect `/Length` while it reads the stream, through as many
/// objects as it meets, and follows an object stream that holds its own length, or an object stored
/// in itself, for ever: 428 bytes aborted the process, which no `Result` survives. Without the guard
/// this test does not fail, it kills its process.
#[test]
fn a_length_read_through_streams_without_end_is_refused() {
    let content = "BT /F1 24 Tf 72 72 Td (Body) Tj ET";
    let mut objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 144] /Contents 4 0 R /Resources << /Font \
          << /F1 6 0 R >> >> >>"
            .to_vec(),
        format!("<< /Length 5 0 R >>\nstream\n{content}\nendstream").into_bytes(),
        content.len().to_string().into_bytes(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
    ];
    let refused = |shape: &str, bytes: &[u8]| {
        let e = Document::open_bytes(bytes, &Profile::default()).expect_err(shape);
        assert_eq!(e.code(), "malformed", "{shape}: {e}");
        assert!(
            e.to_string()
                .contains("which a /Length names, is read through more than 16 others"),
            "{shape}: {e}"
        );
    };
    let length = content.len().to_string();
    let (bytes, key) = with_hybrid_revision(pdf_from_objects(&objects), 5, &length, true);
    // Object stream 8 written again, its own `/Length` indirect.
    let holder = |length: &str| {
        let held = format!("5 0 {}", content.len());
        format!("<< /Type /ObjStm /N 1 /First 4 {length} >>\nstream\n{held}\nendstream")
    };
    // An integer at an offset is how long it may be: the content's length is read through it.
    let legal = with_object(bytes.clone(), 7, "6", "");
    let legal = with_object(legal, 8, &holder("/Length 7 0 R"), "");
    assert_eq!(runs(&extracted(&legal).expect("reads"))[0].text, "Body");
    // Nor is a ring of plain objects followed for ever. Here `lopdf` meets one where two revisions
    // use a pair of numbers each its own way round, and the newest keeps the length in a stream.
    let stream = |length: u32| format!("<< /Length {length} 0 R >>\nstream\n{content}\nendstream");
    let page = String::from_utf8_lossy(&objects[2]).replace("4 0 R", "5 0 R");
    let (ring, key_of_4) = with_hybrid_revision(pdf_from_objects(&objects), 4, &length, true);
    let ring = with_object(ring, 3, &page, "");
    let ring = with_object(ring, 4, &stream(5), "");
    let ring = with_object(ring, 5, &stream(4), &key_of_4);
    assert_eq!(runs(&extracted(&ring).expect("reads"))[0].text, "Body");
    // Nor what a row leads to that is another object: here 8 is said to be where 4 is.
    let four = bytes.windows(8).position(|w| w == b"\n4 0 obj").expect("4") + 1;
    let wrong = with_revision(bytes.clone(), &format!("8 1\n{four:010} 00000 n \n"), "");
    let wrong = with_revision(wrong, "", &key);
    assert_eq!(runs(&extracted(&wrong).expect("reads"))[0].text, "Body");
    // Object 5, which 8 holds, is not. `lopdf` meets it where the newest trailer names the stream
    // that says so, and where an older one does once it loads the file again.
    for (shape, length, keys) in [
        ("the newest section", "/Length 5 0 R", key.as_str()),
        ("an older one", "/Length 5 0 R", ""),
    ] {
        refused(shape, &with_object(bytes.clone(), 8, &holder(length), keys));
    }
    // The newest trailer's stream gives a whole copy of 8, and `lopdf` reads the table next older
    // before it.
    let table = with_object(bytes.clone(), 8, &holder("/Length 5 0 R"), "");
    let table = with_revision(table, "", &key);
    refused("a table before the stream", &table);
    // Trimmed of what follows its end, it is no shorter a way.
    refused("trimmed", &[table.as_slice(), &[b' '; 600]].concat());
    let replaced = |bytes: &[u8], old: &[u8], new: &[u8]| {
        let at = bytes.windows(old.len()).rposition(|w| w == old);
        let at = at.expect("it is there");
        [&bytes[..at], new, &bytes[at + old.len()..]].concat()
    };
    // Written so wherever it stands, the key is `/Length` all the same, and a reference all the
    // same with any blanks before its `R`.
    let escaped = holder("/#4c#65ngth 5 % 0 R\n0 \r\n R");
    refused(
        "the key escaped",
        &replaced(
            &with_object(bytes.clone(), 8, &escaped, &key),
            b"<< /Length 5 0 R >>",
            b"<</#4cength 5%\r0R>>",
        ),
    );
    // Listed as stored in itself, it needs no object stream at all.
    refused(
        "stored in itself",
        &replaced(&bytes, &[2, 0, 0, 0, 8], &[2, 0, 0, 0, 5]),
    );
    // Free in the newest table, which names itself as the section next older: `lopdf` reads the
    // `/XRefStm` for that, and lists object 5 in use.
    let own = replaced(
        &bytes,
        b"/N 1 /First 4 /Length 6 >>",
        b"/First 4 /Length 5 0 R  >>",
    );
    let at = own.len();
    let own = with_revision(own, "5 1\n0000000000 65535 f \n", &key);
    let text = String::from_utf8_lossy(&own[at..]).into_owned();
    let older = text.split("/Prev ").nth(1).expect("a /Prev");
    let older = older.split(' ').next().expect("its offset");
    refused(
        "a section older than itself",
        &replaced(
            &own,
            format!("/Prev {older} ").as_bytes(),
            format!("/Prev {at} ").as_bytes(),
        ),
    );
    // No object stream, and no end a stack can hold.
    objects[4] = b"<< /Length 7 0 R >>\nstream\n\nendstream".to_vec();
    objects.extend(
        (8..20_000).map(|n| format!("<< /Length {n} 0 R >>\nstream\n\nendstream").into_bytes()),
    );
    refused("a chain", &pdf_from_objects(&objects));
}

/// A one-page file, `body` behind it, and a deflated cross-reference stream of its rows and `more`:
/// the offset of each `(number, offset)`, or the object stream of each `(number, container)`.
fn with_rows(page: &str, body: &[u8], placed: &[(u32, usize)], held: &[(u32, u32)]) -> Vec<u8> {
    let mut out = b"%PDF-1.7\n".to_vec();
    let mut rows = Vec::new();
    let mut index = String::new();
    let mut row = |number: u32, kind: u8, field: usize| {
        index += &format!("{number} 1 ");
        let field = u32::try_from(field).expect("small").to_be_bytes();
        rows.extend([&[kind], field.as_slice(), &[0, 0]].concat());
    };
    for (number, object) in [
        (1, "<< /Type /Catalog /Pages 2 0 R >>".to_string()),
        (2, "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string()),
        (
            3,
            format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 144] {page} >>"),
        ),
    ] {
        row(number, 1, out.len());
        out.extend_from_slice(format!("{number} 0 obj\n{object}\nendobj\n").as_bytes());
    }
    let base = out.len();
    out.extend_from_slice(body);
    for &(number, at) in placed {
        row(number, 1, base + at);
    }
    for &(number, container) in held {
        row(number, 2, container as usize);
    }
    let at = out.len();
    let rows = zlib(&rows);
    out.extend_from_slice(
        format!(
            "9999 0 obj\n<< /Type /XRef /Size 10000 /W [1 4 2] /Index [{index}] /Root 1 0 R \
             /Filter /FlateDecode /Length {} >>\nstream\n",
            rows.len()
        )
        .as_bytes(),
    );
    out.extend_from_slice(&rows);
    out.extend_from_slice(format!("\nendstream\nendobj\nstartxref\n{at}\n%%EOF\n").as_bytes());
    out
}

/// Object stream `number`, holding what follows `first` bytes of index, deflated.
fn object_stream(number: u32, first: usize, held: &str, parms: &str) -> Vec<u8> {
    let data = zlib(held.as_bytes());
    let head = format!(
        "{number} 0 obj\n<< /Type /ObjStm /N 1 /First {first} /Filter /FlateDecode {parms} \
         /Length {} >>\nstream\n",
        data.len()
    );
    [head.as_bytes(), &data, b"\nendstream\nendobj\n"].concat()
}

/// The limit a file read too far to be opened is refused by (decision #209).
const OPEN_READS: &str = "bytes read to open the file, 1 MiB and 32 times its own";

/// **What `lopdf` reads to open a file is held to 1 MiB and 32 times the file** (decision #209). It
/// keeps a copy of one object for every row that leads to it, whatever offsets they state, and for
/// every entry of an object stream's index, and unpacks every object stream: files of 1 to 64 KB
/// took 1.3 to 5 GB, most of them to exit 0. Each shape is refused by one count, and reads where
/// it stays within it.
#[test]
fn a_file_that_takes_too_much_reading_to_open_is_refused() {
    let refused = |shape: &str, bytes: &[u8]| {
        let e = Document::open_bytes(bytes, &Profile::default()).expect_err(shape);
        assert_eq!(
            resource_limit(e),
            (
                OPEN_READS.to_string(),
                ((1 << 20) + bytes.len() * 32).to_string()
            ),
            "{shape}"
        );
    };
    let reads = |shape: &str, bytes: &[u8]| {
        let doc = Document::open_bytes(bytes, &Profile::default());
        assert_eq!(doc.expect(shape).page_count(), 1, "{shape}");
    };
    let array = format!("[{}]", "0 ".repeat(20_000));

    // Each object's header is a comment to the object before it, so all read one `value`. `more`
    // stands behind it: objects, each with its number.
    let with = |count: u32, value: &str, more: &[(u32, Vec<u8>)], held: &[(u32, u32)]| {
        let heads: String = (0..count).map(|i| format!("{} 0 obj%", 100 + i)).collect();
        let mut rows: Vec<_> = (0..count).map(|i| (100 + i, i as usize * 10)).collect();
        let mut body = format!("{heads}\n{value}\nendobj\n").into_bytes();
        for (number, object) in more {
            rows.push((*number, body.len()));
            body.extend_from_slice(object);
        }
        with_rows("", &body, &rows, held)
    };
    let shared = |count: u32, value: &str| with(count, value, &[], &[]);
    reads("ten rows, one array", &shared(10, &array));
    refused("rows, one array", &shared(100, &array));
    refused(
        "rows, one string",
        &shared(100, &array.replace('[', "(").replace(']', ")")),
    );
    refused(
        "rows, one hex string",
        &shared(100, &format!("<{}>", "0 ".repeat(20_000))),
    );
    refused(
        "rows, one name",
        &shared(100, &format!("/{}", "n".repeat(40_000))),
    );
    refused(
        "rows, one that never ends",
        &shared(100, &array.replace(']', "")),
    );
    // One stream, its length there or in an object stream.
    let data = format!("stream \t\n{array}\nendstream");
    let length = array.len();
    for dict in [
        format!("/Length {length}"),
        format!("/Length +{length}"),
        // The one `lopdf` takes is neither the first, the last nor the least.
        format!("/A << /Length 1 >> /Length {length} /B << /Length 1 >>"),
    ] {
        refused(&dict, &shared(100, &format!("<< {dict} >> {data}")));
    }
    reads(
        "a length past the end of the file",
        &shared(1, &format!("<< /Length {} >> {data}", i64::MAX)),
    );
    let past = shared(1, &format!("<< /Length {} >> {data}", u64::MAX));
    Document::open_bytes(&past, &Profile::default()).expect_err("a length past any integer");
    // What the length names may name another, and `lopdf` reads no reference behind a sign.
    let chained = |count: u32| {
        let objects = ["% a\n21 0 %\nR", "22 0 R", "+30 0 R"].iter().zip(20..);
        let objects: Vec<_> = objects
            .map(|(object, number)| {
                let object = object.replace("30", &length.to_string());
                (
                    number,
                    format!("{number} 0 obj\n{object}\nendobj\n").into_bytes(),
                )
            })
            .collect();
        with(
            count,
            &format!("<< /Length 20 0 R >> {data}"),
            &objects,
            &[],
        )
    };
    reads("ten rows, a chained length", &chained(10));
    refused("rows, a chained length", &chained(100));
    let packed = |count: u32, held: &str| {
        let stream = (10, object_stream(10, 5, held, ""));
        with(
            count,
            &format!("<< /Length 20 0 R >> {data}"),
            &[stream],
            &[(20, 10)],
        )
    };
    let stated = format!("20 0 {length}");
    reads("ten rows, a packed length", &packed(10, &stated));
    refused("rows, a packed length", &packed(100, &stated));
    // Nor is a stream that unpacks to much read for a length in it.
    let bomb = format!("20 0 {length}{}", " ".repeat(4_000_000));
    refused("a length in a bomb", &packed(1, &bomb));
    // Nor is an object stream whose own length another holds, which `lopdf` unpacks as it finds it.
    let hidden = object_stream(11, 5, &format!("30 0 [{}]", "0 ".repeat(2_000_000)), "");
    let hidden = String::from_utf8_lossy(&hidden).find("/Length").map(|at| {
        let (dict, rest) = hidden.split_at(at);
        let data = rest.windows(6).position(|w| w == b"stream").expect("data");
        let stated = rest[8..].split(|&c| c == b' ').next().expect("a length");
        let stated = String::from_utf8_lossy(stated).into_owned();
        (
            [dict, b"/Length 20 0 R >>\n", &rest[data..]].concat(),
            stated,
        )
    });
    let (hidden, stated) = hidden.expect("a /Length");
    let stated = object_stream(10, 5, &format!("20 0 {stated}"), "");
    refused(
        "a bomb whose length is packed",
        &with(0, "", &[(10, stated), (11, hidden)], &[(20, 10), (30, 11)]),
    );
    // The object a length names is read again for each stream, whatever it is.
    let named = |count: u32| {
        let stream = |i| {
            (
                200 + i,
                format!("{} 0 obj\n<< /Length 20 0 R >> stream\n", 200 + i),
            )
        };
        let streams = (0..count).map(stream).map(|(n, s)| (n, s.into_bytes()));
        let target = (20, format!("20 0 obj\n{array}\nendobj\n").into_bytes());
        with(0, "", &streams.chain([target]).collect::<Vec<_>>(), &[])
    };
    refused("streams, one object for their length", &named(100));
    // No row states the length's number, and `lopdf` finds it by the header another row leads to.
    let by_header = |count: u32| {
        let length = (21, format!("20 0 obj\n{length}\nendobj\n").into_bytes());
        with(
            count,
            &format!("<< /Length 20 0 R >> {data}"),
            &[length],
            &[],
        )
    };
    refused("rows, a length found by its header", &by_header(100));
    // A length at an offset, which `lopdf` reads with the data it gives for each row, and one that
    // names a stream, whose own data `lopdf` reads to find it is none.
    let at_offset = |count: u32, object: &str| {
        let more = [
            (20, format!("20 0 obj\n{object}\nendobj\n").into_bytes()),
            (21, format!("21 0 obj {length}\nendobj\n").into_bytes()),
        ];
        with(count, &format!("<< /Length 20 0 R >> {data}"), &more, &[])
    };
    reads(
        "ten rows, a length at an offset",
        &at_offset(10, &length.to_string()),
    );
    refused(
        "rows, a length at an offset",
        &at_offset(100, &length.to_string()),
    );
    refused(
        "rows, a length that names a stream",
        &at_offset(100, &format!("<< /Length 21 0 R >> {data}")),
    );
    // What the engine reads to follow a length is counted too, before `lopdf` reads it again.
    reads("forty rows, one array", &shared(40, &array));
    let names: String = (100..140).map(|n| format!("/Length {n} 0 R ")).collect();
    refused(
        "forty rows a length names",
        &shared(40, &format!("{array} %{names}")),
    );

    // One object stream of much, or whose index states one object many times, or objects that
    // start inside each other: brackets, and a comment behind each.
    let one = |first: usize, held: &str| {
        let stream = (10, object_stream(10, first, held, ""));
        with(0, "", &[stream], &[(20, 10)])
    };
    let index = |offsets: &[usize]| -> String {
        let entry = |(i, at): (usize, &usize)| format!("{} {at} ", 20 + i);
        offsets.iter().enumerate().map(entry).collect()
    };
    reads("an object stream", &one(5, "20 0 [1 (a) % b\n]"));
    let most = format!("20 0 [{}]", "0 ".repeat(500_000));
    reads("1 MB in a file of 2 KB", &one(5, &most));
    // A `[` makes `lopdf` room for four objects, and counts for nine bytes.
    let arrays = format!("20 0 [{}]", "[]".repeat(120_000));
    refused("as many arrays as that holds", &one(5, &arrays));
    let blank = format!("20 0 1{}", " ".repeat(400_000));
    let streams = [10, 11, 12].map(|number| (number, object_stream(number, 5, &blank, "")));
    refused("three of blanks", &with(0, "", &streams, &[(20, 10)]));
    let much = (
        10,
        object_stream(10, 5, &format!("20 0 [{}]", "0 ".repeat(500_000)), ""),
    );
    let both = |rows: u32| with(rows, &array, &[much.clone()], &[(20, 10)]);
    reads("one row and an object stream", &both(1));
    refused("forty rows and an object stream", &both(40));
    // What an index states past the end, or in a stream of no `/Type`, is not read, as by `lopdf`.
    let mut untyped = one(5, "20 0 1");
    let at = untyped
        .windows(6)
        .position(|w| w == b"ObjStm")
        .expect("its /Type");
    untyped[at] = b'X';
    let e = Document::open_bytes(&untyped, &Profile::default()).expect_err("no /Type");
    assert!(e.to_string().contains("object 20 0 R is in use"), "{e}");
    let e = Document::open_bytes(&one(5, "20 9 1"), &Profile::default()).expect_err("past the end");
    assert!(e.to_string().contains("object 20 0 R is in use"), "{e}");
    refused("a bomb", &one(5, &format!("20 0 {}", array.repeat(40))));
    let held = |offsets: &[usize], objects: &str| {
        let index = index(offsets);
        one(index.len(), &format!("{index}{objects}"))
    };
    refused(
        "one object many times",
        &held(&[0; 100], &format!(" {array}")),
    );
    // Counted no further than it is refused, and each length read once, however many name it: to
    // count either in full took minutes.
    refused(
        "as often as it is long",
        &held(&vec![0; 60_000], &array.repeat(25)),
    );
    let circle = |number: u32, next: u32| {
        let object = format!("{number} 0 obj{}{next} 0 R endobj\n", " ".repeat(30_000));
        (number, object.into_bytes())
    };
    let names = format!("({})", "/Length 20 0 R ".repeat(4_000));
    reads(
        "lengths in a circle",
        &with(1, &names, &[circle(20, 21), circle(21, 20)], &[]),
    );
    // And each object read once, however many lengths lead to it: here 1,000 lengths an object
    // stream holds, 30 KB of blanks behind its header.
    let index: String = (0..1_000)
        .map(|i| format!("{} {} ", 20 + i, 2 * i))
        .collect();
    let stream = object_stream(
        10,
        index.len(),
        &format!("{index}{}", "1 ".repeat(1_000)),
        "",
    );
    let stream = [&stream[..8], " ".repeat(30_000).as_bytes(), &stream[8..]].concat();
    let names: String = (0..1_000)
        .map(|i| format!("/Length {} 0 R ", 20 + i))
        .collect();
    let packed: Vec<_> = (0..1_000).map(|i| (20 + i, 10)).collect();
    reads(
        "lengths in one object stream",
        &with(0, &format!("({names})"), &[(10, stream)], &packed),
    );
    let nested: Vec<usize> = (0..90).collect();
    let objects = format!("{}{array}{}", "[".repeat(89), "]".repeat(89));
    refused("nested", &held(&nested, &objects));
    let commented: Vec<usize> = (0..200).map(|i| i * 2).collect();
    refused(
        "comments",
        &held(
            &commented,
            &format!("{}\n{}", "[%".repeat(200), &array[1..]),
        ),
    );
    refused(
        "a string that hides a bracket",
        &held(
            &(0..90).map(|i| i * 5).collect::<Vec<_>>(),
            &format!("{}{array}{}", "[(]) ".repeat(89), "]".repeat(89)),
        ),
    );
    let name = format!("/{}", "n".repeat(40_000));
    refused("one name", &held(&(0..200).collect::<Vec<_>>(), &name));
    // Read again from where an earlier entry started, a value costs all it holds again.
    let again = format!("[{}] 1", "[]".repeat(20_000));
    refused(
        "one array read again",
        &held(&[0, 40_003].repeat(10), &again),
    );
    // Nor is an array cut short where the next entry starts inside it.
    let inside = format!("[[] {}]", "[]".repeat(60_000));
    refused("an entry inside an array", &held(&[0, 4], &inside));

    // What `lopdf` reads each time of no object, before or behind one: blanks, digits, a comment no
    // line ends, and the rest of what may be a reference.
    let rows: Vec<_> = (0..100).map(|i| (100 + i, i as usize % 2)).collect();
    let blank = " ".repeat(60_000);
    for around in [
        format!("{blank}x\n"),
        "1".repeat(60_000),
        format!("7 0{blank}x"),
        format!(" 7 0 obj 1{blank}endobj\n"),
        format!(" 7 0 obj 1 endobj{blank}\n"),
        format!(" 7 0 obj 1 0{blank}x"),
        format!(" 7 0 obj << /Length 0 >> stream\n\nendstream{blank}"),
    ] {
        let bytes = with_rows("", around.as_bytes(), &rows, &[]);
        refused(&around.trim()[..9.min(around.trim().len())], &bytes);
    }
    for behind in [
        format!("1{blank}"),
        format!("1 0{blank}x"),
        format!("<00>{blank}"),
    ] {
        refused(&behind[..5], &held(&[0; 100], &behind));
    }
    // Rows only an `/XRefStm` states that `lopdf` passes over, which its second load reads.
    let hidden = |count: u32| {
        let objects = pdf_from_objects(&[
            b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 144] >>".to_vec(),
        ]);
        let mut bytes = objects;
        let text = String::from_utf8(bytes.clone()).expect("text");
        let (_, table) = text.split_once("xref\n").expect("a table");
        let (table, _) = table.split_once("startxref").expect("its trailer");
        let at = bytes.len();
        bytes.extend_from_slice(format!("7 0 obj\n{array}\nendobj\n").as_bytes());
        let stream = bytes.len();
        let row = [
            &[1],
            &u32::try_from(at).expect("small").to_be_bytes()[..],
            &[0, 0],
        ]
        .concat();
        let rows = zlib(&row.repeat(count as usize));
        bytes.extend_from_slice(
            format!(
                "9 0 obj\n<< /Type /XRef /Size 999 /W [1 4 2] /Index [7 {count}] /Filter \
                 /FlateDecode /Length {} >>\nstream\n",
                rows.len()
            )
            .as_bytes(),
        );
        bytes.extend_from_slice(&rows);
        bytes.extend_from_slice(b"\nendstream\nendobj\n");
        let at = bytes.len();
        let table = table.replace("/Root", &format!("/XRefStm {stream} /Root"));
        bytes.extend_from_slice(format!("xref\n{table}startxref\n{at}\n%%EOF\n").as_bytes());
        bytes
    };
    reads("a hidden row", &hidden(1));
    refused("hidden rows", &hidden(200));

    // Rows alone, free ones too, whatever their width.
    let free = |count: usize, w: [usize; 3]| {
        let mut bytes = with_rows("", b"", &[], &[]);
        let at = bytes.len();
        let rows = zlib(&vec![0; count * w.iter().sum::<usize>()]);
        let prev = String::from_utf8_lossy(&bytes);
        let prev = prev.rsplit("startxref\n").next().expect("a startxref");
        let prev = prev.lines().next().expect("its offset").to_string();
        bytes.extend_from_slice(
            format!(
                "9998 0 obj\n<< /Type /XRef /Size {0} /W [{1} {2} {3}] /Index [10000 {count}] \
                 /Root 1 0 R /Prev {prev} /Filter /FlateDecode /Length {4} >>\nstream\n",
                10_000 + count,
                w[0],
                w[1],
                w[2],
                rows.len()
            )
            .as_bytes(),
        );
        bytes.extend_from_slice(&rows);
        bytes
            .extend_from_slice(format!("\nendstream\nendobj\nstartxref\n{at}\n%%EOF\n").as_bytes());
        bytes
    };
    reads("free rows", &free(5_000, [1, 4, 2]));
    refused("too many free rows", &free(400_000, [1, 4, 2]));
    refused("too many rows of a byte", &free(500_000, [1, 0, 0]));
    // One cross-reference stream of much, which each section names from another blank before it:
    // much data, or a dictionary of much.
    let again = |count: usize, zeros: usize, dict: &str| {
        let mut bytes = with_rows("", &b" ".repeat(count), &[], &[]);
        let at = bytes.len() - count;
        let rows = zlib(&vec![0; zeros]);
        let head = format!(
            "{}9998 0 obj\n<< /Type /XRef /Size 2 /W [1 4 2] /Index [0 1] {dict}/Filter \
             /FlateDecode /Length {} >>\nstream\n",
            " ".repeat(count),
            rows.len()
        );
        bytes.extend([head.as_bytes(), &rows, b"\nendstream\nendobj\n"].concat());
        for i in 0..count {
            bytes = with_revision(bytes, "", &format!("/XRefStm {} ", at + count + i));
        }
        bytes
    };
    reads("a cross-reference stream of much", &again(1, 700_000, ""));
    refused("as often as sections name it", &again(8, 700_000, ""));
    let dict = format!("/X [{}] ", "0 ".repeat(50_000));
    reads("a dictionary of much", &again(1, 7, &dict));
    refused("as often as sections name it", &again(60, 7, &dict));
}

/// **An encrypted file's object streams are held to the same count** (decision #209). `lopdf`
/// unpacks them itself as it loads, deciphered, whatever their `/Type`.
#[test]
fn an_encrypted_file_that_takes_too_much_reading_to_open_is_refused() {
    let encrypted = |held: &str, kind: &str, columns: i64| {
        let mut container = (0, 0);
        let data = zlib(held.as_bytes());
        let bytes = saved(aes_encrypted_annotations(|doc| {
            let mut stream = lopdf::Stream::new(lopdf::Dictionary::new(), data);
            for (key, value) in [
                ("First", 7.into()),
                ("N", 1.into()),
                ("Filter", name("FlateDecode")),
            ] {
                stream.dict.set(key, value);
            }
            if !kind.is_empty() {
                stream.dict.set("Type", name(kind));
            }
            if columns > 0 {
                let mut parms = lopdf::Dictionary::new();
                parms.set("Predictor", 12);
                parms.set("Columns", columns);
                stream.dict.set("DecodeParms", parms);
            }
            container = doc.add_object(stream);
        }));
        // `lopdf` writes no object stream, so it is named one here.
        let named: Vec<_> = bytes.windows(6).map(|w| w == b"Packed").collect();
        let mut bytes = bytes;
        for (at, _) in named.iter().enumerate().filter(|(_, &named)| named) {
            bytes[at..at + 6].copy_from_slice(b"ObjStm");
        }
        let loaded = lopdf::Document::load_mem(&bytes[..]).expect("lopdf loads it");
        let root = loaded
            .trailer
            .get(b"Root")
            .and_then(lopdf::Object::as_reference);
        let state = loaded.encryption_state.as_ref();
        let encrypt = state.and_then(lopdf::EncryptionState::encrypt_object_id);
        let (root, encrypt) = (root.expect("a /Root").0, encrypt.expect("an /Encrypt").0);
        let row = [&[2][..], &container.0.to_be_bytes(), &[0, 0]].concat();
        let at = bytes.len();
        let head = format!(
            "999 0 obj\n<< /Type /XRef /Size 1000 /Index [900 1] /W [1 4 2] /Root {root} 0 R \
             /Encrypt {encrypt} 0 R /ID [(0123456789abcdef) (0123456789abcdef)] /Prev {} \
             /Length {} >>\nstream\n",
            loaded.xref_start,
            row.len()
        );
        let end = format!("\nendstream\nendobj\nstartxref\n{at}\n%%EOF\n");
        [&bytes, head.as_bytes(), &row, end.as_bytes()].concat()
    };
    for kind in ["Packed", ""] {
        let small = encrypted("900 0  [1 2 3]", kind, 0);
        let doc = Document::open_bytes(&small, &Profile::default()).expect("reads");
        assert!(doc.opened_encrypted(), "the control: it is ciphertext");
        let refusal =
            |bytes: &[u8]| Document::open_bytes(bytes, &Profile::default()).expect_err("a bomb");
        let bomb = format!("900 0  [{}]", "0 ".repeat(1_000_000));
        assert_eq!(
            resource_limit(refusal(&encrypted(&bomb, kind, 0))).0,
            OPEN_READS
        );
        // A predictor row is as wide however little there is to read.
        let e = refusal(&encrypted("900 0  [1 2 3]", kind, 1 << 21));
        assert!(e.to_string().contains("object 900 0 R is in use"), "{e}");
    }
}

/// **So is the copy `lopdf` takes of each object of an encrypted file**, up to the next `endobj`,
/// before it reads any (decision #209): objects of one integer, and no `endobj` behind them.
#[test]
fn an_encrypted_file_that_takes_too_much_copying_to_open_is_refused() {
    let with = |count: u32| {
        let mut bytes = saved(aes_encrypted_annotations(|_| {}));
        let loaded = lopdf::Document::load_mem(&bytes).expect("lopdf loads it");
        let root = loaded
            .trailer
            .get(b"Root")
            .and_then(lopdf::Object::as_reference);
        let state = loaded.encryption_state.as_ref();
        let encrypt = state.and_then(lopdf::EncryptionState::encrypt_object_id);
        let (root, encrypt) = (root.expect("a /Root").0, encrypt.expect("an /Encrypt").0);
        let mut rows = Vec::new();
        for number in 1_000..1_000 + count {
            let at = u32::try_from(bytes.len()).expect("small").to_be_bytes();
            rows.extend([&[1], at.as_slice(), &[0, 0]].concat());
            bytes.extend_from_slice(format!("{number} 0 obj 1\n").as_bytes());
        }
        let at = bytes.len();
        bytes.extend_from_slice(
            format!(
                "999 0 obj\n<< /Type /XRef /Size 9999 /Index [1000 {count}] /W [1 4 2] /Root {root} \
                 0 R /Encrypt {encrypt} 0 R /ID [(0123456789abcdef) (0123456789abcdef)] /Prev {} \
                 /Length {} >>\nstream\n",
                loaded.xref_start,
                rows.len()
            )
            .as_bytes(),
        );
        bytes.extend_from_slice(&rows);
        bytes.extend_from_slice(format!("\nendstream\nstartxref\n{at}\n%%EOF\n").as_bytes());
        Document::open_bytes(&bytes, &Profile::default())
    };
    assert!(with(10).expect("reads").opened_encrypted());
    let (limit, _) = resource_limit(with(5_000).expect_err("copied"));
    assert_eq!(limit, OPEN_READS);
    // A file that is not encrypted is read where it stands, and the same objects read.
    let body: String = (1_000..6_000).map(|n| format!("{n} 0 obj 1\n")).collect();
    let rows: Vec<_> = (0..5_000).map(|i| (1_000 + i, 13 * i as usize)).collect();
    let plain = with_rows("", body.as_bytes(), &rows, &[]);
    Document::open_bytes(&plain, &Profile::default()).expect("not copied");
}

/// **A length an object stream holds is counted where it is unpacked** (decision #209), once,
/// however many streams name it: `lopdf` is given no row of an object in one then, and reads none
/// of it for each stream.
#[test]
fn a_packed_length_many_streams_name_is_counted_once() {
    let data = "0 ".repeat(20);
    let mut body = String::new();
    let mut placed = Vec::new();
    for i in 0..200 {
        placed.push((100 + i, body.len()));
        body += &format!(
            "{} 0 obj\n<< /Length 20 0 R >>\nstream\n{data}\nendstream\nendobj\n",
            100 + i
        );
    }
    let held = format!("20 0 {}{}", data.len(), " ".repeat(20_000));
    placed.push((10, body.len()));
    body += &format!(
        "10 0 obj\n<< /Type /ObjStm /N 1 /First 5 /Length {} >>\nstream\n{held}\nendstream\n\
         endobj\n",
        held.len()
    );
    let bytes = with_rows("", body.as_bytes(), &placed, &[(20, 10)]);
    Document::open_bytes(&bytes, &Profile::default()).expect("reads");
}

/// **A stream whose `/Length` an object stream holds reads as `lopdf` read it** (decision #209).
/// The engine unpacks object streams itself, after `lopdf` has loaded the rest, so it gives such a
/// stream its data once the length is there: an object stream whose own length another holds,
/// three deep, reads. A length that does not end at `endstream` leaves the stream its bare
/// dictionary, as `lopdf` leaves it, and a file whose highest number has no next is refused, as
/// `lopdf` refuses it, though it is never shown that number.
#[test]
fn a_stream_whose_length_an_object_stream_holds_reads_as_lopdf_reads_it() {
    let content = "BT /F1 24 Tf 72 72 Td (Body) Tj ET";
    let page = "/Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >>";
    // Object stream 10 holds 20, the content's length; 11 holds 21, 10's, and so on.
    let nested = |depth: u32, length: usize, more: &[(u32, u32)], rows: &[(u32, usize)]| {
        let mut body =
            "5 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>\nendobj\n".to_string();
        let mut placed = [&[(5, 0)], rows].concat();
        placed.push((4, body.len()));
        body += &format!("4 0 obj\n<< /Length 20 0 R >>\nstream\n{content}\nendstream\nendobj\n");
        let (mut value, mut held) = (length, more.to_vec());
        for i in 0..depth {
            let index = format!("{} 0 ", 20 + i);
            let data = format!("{index}{value}");
            let own = match i + 1 == depth {
                true => data.len().to_string(),
                false => format!("{} 0 R", 21 + i),
            };
            placed.push((10 + i, body.len()));
            body += &format!(
                "{} 0 obj\n<< /Type /ObjStm /N 1 /First {} /Length {own} >>\nstream\n{data}\n\
                 endstream\nendobj\n",
                10 + i,
                index.len()
            );
            held.push((20 + i, 10 + i));
            value = data.len();
        }
        with_rows(page, body.as_bytes(), &placed, &held)
    };
    for depth in 1..=3 {
        let a = extracted(&nested(depth, content.len(), &[], &[])).expect("reads");
        assert_eq!(runs(&a)[0].text, "Body", "{depth} deep");
    }
    let e = extracted(&nested(1, content.len() - 3, &[], &[])).expect_err("short");
    assert!(
        e.to_string().contains(
            "/Contents names 4 0 R, which the cross-reference table lists but which did \
                       not load as a stream"
        ),
        "{e}"
    );
    let no_next = nested(1, content.len(), &[(u32::MAX, 10)], &[]);
    let e = Document::open_bytes(&no_next, &Profile::default()).expect_err("no next");
    assert!(
        e.to_string().contains("invalid cross reference table"),
        "{e}"
    );
    // `lopdf` is given a copy of such a file that goes on with a section of its own. A row where
    // the file ends leads nowhere in it, as in the file, and reads nothing: 5,000 took 267 MB.
    let mut past = b"%PDF-1.7\n1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n".to_vec();
    let row =
        |kind: u8, field: usize| [&[kind], &(field as u32).to_be_bytes()[..], &[0, 0]].concat();
    let mut rows = row(1, 9);
    for object in [
        "2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n",
        "3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 9 9] >>\nendobj\n",
        "10 0 obj\n<< /Type /ObjStm /N 1 /First 5 /Length 6 >>\nstream\n20 0 5\nendstream\n\
         endobj\n",
        "11 0 obj\n<< /Length 20 0 R >>\nstream\nabcde\nendstream\nendobj\n",
    ] {
        rows.extend(row(1, past.len()));
        past.extend_from_slice(object.as_bytes());
    }
    rows.extend(row(2, 10));
    let at = past.len();
    // Each of 2,000 rows where the file ends, once it is written. The trailer is long, as the
    // section the copy goes on with.
    let head = format!(
        "99 0 obj\n<< /Type /XRef /Size 2100 /W [1 4 2] /Index [1 3 10 2 20 1 100 2000] /Root 1 0 R \
         /X [{}] /Length {} >>\nstream\n",
        "0 ".repeat(5_000),
        rows.len() + 2_000 * 7
    );
    let tail = format!("\nendstream\nendobj\nstartxref\n{at}\n%%EOF\n");
    let file = |end: usize| {
        let rows = [rows.clone(), row(1, end).repeat(2_000)].concat();
        [&past[..], head.as_bytes(), &rows, tail.as_bytes()].concat()
    };
    let end = file(0).len();
    let e = Document::open_bytes(&file(end), &Profile::default()).expect_err("past");
    assert!(
        e.to_string()
            .contains("object 100 0 R is in use in the cross-reference table and did not load"),
        "{e}"
    );
    // Each link of a chain whose rows lead to the next link's bytes takes a round of its own, as
    // no length check follows a row to an object of another number: past 16 it is refused.
    let rounds = |links: u32| {
        let (mut body, mut at) = (String::new(), Vec::new());
        for i in 1..=links {
            let length = match i == links {
                true => "12".to_string(),
                false => format!("{} 0 R", 60_000 + i),
            };
            at.push(body.len());
            body += &format!(
                "{} 0 obj\n<< /Type /ObjStm /N 1 /First 8 /Length {length} >>\nstream\n{:<12}\n\
                 endstream\nendobj\n",
                20_000 + i,
                format!("{} 0 12", 60_000 + i - 1)
            );
        }
        let placed: Vec<_> = (1..=links)
            .map(|i| (20_000 + i, at[(i % links) as usize]))
            .collect();
        let held: Vec<_> = (1..links).map(|i| (60_000 + i, 20_001 + i)).collect();
        with_rows("", body.as_bytes(), &placed, &held)
    };
    Document::open_bytes(&rounds(10), &Profile::default()).expect("ten links");
    let e = Document::open_bytes(&rounds(20), &Profile::default()).expect_err("twenty");
    assert!(e.to_string().contains("nested more than 16 deep"), "{e}");
    // A stream whose length names nothing, and that has no data, reads empty.
    let empty = "4 0 obj\n<< /Length 9 0 R >>\nstream\n\nendstream\nendobj\n";
    extracted(&with_rows(
        "/Contents 4 0 R",
        empty.as_bytes(),
        &[(4, 0)],
        &[],
    ))
    .expect("empty");
    // An empty list of filters decodes to nothing, so the object stream holds nothing.
    let empty =
        "10 0 obj\n<< /Type /ObjStm /N 1 /First 5 /Filter [] /Length 6 >>\nstream\n20 0 1\n\
                 endstream\nendobj\n";
    let empty = with_rows("", empty.as_bytes(), &[(10, 0)], &[(20, 10)]);
    let e = Document::open_bytes(&empty, &Profile::default()).expect_err("no filter");
    assert!(e.to_string().contains("object 20 0 R is in use"), "{e}");
    // `lopdf` unpacks an object stream only where its length resolves at once, so not through a
    // reference that names another: a chain of them took a round of the engine's for each link.
    let chain = |plain: bool| {
        let mut body = String::new();
        let (mut placed, mut held) = (Vec::new(), vec![(30, 10)]);
        // Object stream 11 holds the length of 10, as object 20, and 12 that of 11, as 21.
        let mut value = "30 0 [1]".to_string();
        for i in 0..3_u32 {
            let length = match (i, plain) {
                (2, _) => value.len().to_string(),
                (_, true) => format!("{} 0 R", 40 + i),
                (_, false) => format!("{} 0 R", 20 + i),
            };
            placed.push((10 + i, body.len()));
            body += &format!(
                "{} 0 obj\n<< /Type /ObjStm /N 1 /First 5 /Length {length} >>\nstream\n{value}\n\
                 endstream\nendobj\n",
                10 + i
            );
            if i < 2 {
                held.push((20 + i, 11 + i));
                placed.push((40 + i, body.len()));
                body += &format!("{} 0 obj\n{} 0 R\nendobj\n", 40 + i, 20 + i);
            }
            value = format!("{} 0 {:<3}", 20 + i, value.len());
        }
        with_rows("", body.as_bytes(), &placed, &held)
    };
    Document::open_bytes(&chain(false), &Profile::default()).expect("at once");
    let e = Document::open_bytes(&chain(true), &Profile::default()).expect_err("through others");
    assert!(
        e.to_string().contains("whose /Length does not resolve"),
        "{e}"
    );
    // An object stream whose own length is never found stays as the file writes it.
    let never =
        "7 0 obj\n<< /Length 8 0 R /Type /ObjStm /N 0 /First 0 >>\nstream\n\nendstream\nendobj\n";
    let never = with_rows("", never.as_bytes(), &[(7, 0)], &[]);
    let doc = Document::open_bytes(&never, &Profile::default()).expect("reads");
    let profile = Profile::default();
    let a = ethos_parser_pdf::extract(&doc, &profile).expect("extracts");
    let copy = ethos_parser_pdf::build_overlay(&doc, &a, &profile).expect("overlays");
    assert!(
        !copy.windows(10).any(|w| w == b"/Type null"),
        "written as it was"
    );
    // What it would find no start of, past the last 512 bytes, is still trimmed and declared.
    let tail = [nested(1, content.len(), &[], &[]), vec![b' '; 600]].concat();
    let doc = Document::open_bytes(&tail, &Profile::default()).expect("trimmed");
    assert_eq!(doc.bytes_trimmed_after_eof(), Some(600));
    // Nor one whose `startxref` stands further than 25 bytes before `%%EOF`, as `lopdf` looks.
    let far = nested(1, content.len(), &[], &[]);
    let far = [&far[..far.len() - 6], &[b' '; 30], b"%%EOF\n"].concat();
    let e = Document::open_bytes(&far, &Profile::default()).expect_err("no start");
    assert!(e.to_string().contains("invalid start value"), "{e}");
    // Nor one written otherwise than `lopdf` reads it: the offset on the line of `startxref`.
    let same = nested(1, content.len(), &[], &[]);
    let at = same
        .windows(10)
        .rposition(|w| w == b"startxref\n")
        .expect("a startxref")
        + 9;
    let same = [&same[..at], b" ", &same[at + 1..]].concat();
    let e = Document::open_bytes(&same, &Profile::default()).expect_err("one line");
    assert!(e.to_string().contains("invalid start value"), "{e}");
    // And the trailer it writes a copy with keeps its strings as the file writes them.
    let id = with_revision(nested(1, content.len(), &[], &[]), "", "/ID [(abc) (def)] ");
    let doc = Document::open_bytes(&id, &Profile::default()).expect("reads");
    let profile = Profile::default();
    let a = ethos_parser_pdf::extract(&doc, &profile).expect("extracts");
    let copy = ethos_parser_pdf::build_overlay(&doc, &a, &profile).expect("overlays");
    assert!(copy.windows(5).any(|w| w == b"(abc)"), "a literal /ID");
    // And with a cross-reference stream where the file's newest section is one.
    let doc = Document::open_bytes(&nested(1, content.len(), &[], &[]), &profile).expect("reads");
    let a = ethos_parser_pdf::extract(&doc, &profile).expect("extracts");
    let copy = ethos_parser_pdf::build_overlay(&doc, &a, &profile).expect("overlays");
    assert!(!copy.windows(6).any(|w| w == b"\nxref\n"), "a stream");
}

/// **A file loaded twice is read on one budget** (decision #209). Where `lopdf`'s own table places
/// an object otherwise than the sections do, the file is loaded again (decision #207), and each
/// load unpacks every object stream: two loads of 60% of what the file may read are refused.
#[test]
fn a_file_loaded_twice_is_read_on_one_budget() {
    let array = format!("[{}]", "0 ".repeat(10_000));
    let index: String = (0..60).map(|i| format!("{} 0 ", 20 + i)).collect();
    let data = format!("{index}{array}");
    let held = format!(
        "10 0 obj\n<< /Type /ObjStm /N 60 /First {} /Length {} >>\nstream\n{data}\nendstream\n\
         endobj\n",
        index.len(),
        data.len()
    );
    let once = with_rows("", held.as_bytes(), &[(10, 0)], &[]);
    Document::open_bytes(&once, &Profile::default()).expect("loaded once");
    let (twice, _) = with_hybrid_revision(once, 6, "null", true);
    let e = Document::open_bytes(&with_revision(twice, "", ""), &Profile::default())
        .expect_err("loaded twice");
    assert_eq!(resource_limit(e).0, OPEN_READS);
}

/// **A stream of an encrypted file whose `/Length` an object stream holds reads whole, and one
/// whose `/Length` leads nowhere is refused** (decision #209). `lopdf` loads such a stream without
/// its data and, deciphering nothing, states 0 as its length: the engine reads the length the file
/// states. It reads an encrypted file's objects from copies that start at their offsets, so a
/// stream left without data is looked for `endstream` behind from there: from byte 0, another
/// stream's stood where its data began, and the stream was read empty, exit 0.
#[test]
fn an_encrypted_stream_whose_length_an_object_stream_holds_reads_whole() {
    use lopdf::encryption::crypt_filters::{Aes128CryptFilter, CryptFilter};
    type State = fn(&lopdf::Document) -> lopdf::EncryptionState;
    let rc4: State = |doc| {
        lopdf::EncryptionState::try_from(lopdf::EncryptionVersion::V1 {
            document: doc,
            owner_password: "owner",
            user_password: "",
            permissions: lopdf::Permissions::default(),
        })
        .expect("RC4-40")
    };
    let aes: State = |doc| {
        let aes: std::sync::Arc<dyn CryptFilter> = std::sync::Arc::new(Aes128CryptFilter);
        lopdf::EncryptionState::try_from(lopdf::EncryptionVersion::V4 {
            document: doc,
            encrypt_metadata: true,
            crypt_filters: std::collections::BTreeMap::from([(b"StdCF".to_vec(), aes)]),
            stream_filter: b"StdCF".to_vec(),
            string_filter: b"StdCF".to_vec(),
            owner_password: "owner",
            user_password: "",
            permissions: lopdf::Permissions::default(),
        })
        .expect("AES-128")
    };
    let original = std::fs::read(engine_fx("measured-ink-box")).expect("fixture readable");
    let texts = |a: &ExtractArtifact| runs(a).iter().map(|r| r.text.clone()).collect::<Vec<_>>();
    let expected = texts(&extracted(&original).expect("the control reads"));
    // The page's content stream, its `/Length` stored in object stream `container` as object 900.
    // Where `raw`, its data is those bytes instead of its ciphertext.
    let packed = |state: State, raw: Option<&[u8]>| {
        let mut doc = lopdf::Document::load_mem(&original).expect("lopdf loads");
        let id = lopdf::Object::String(
            b"0123456789abcdef".to_vec(),
            lopdf::StringFormat::Hexadecimal,
        );
        doc.trailer.set("ID", vec![id.clone(), id]);
        let content = doc.get_page_contents(doc.get_pages()[&1])[0];
        let state = state(&doc);
        let mut sealed = doc.get_object(content).expect("its content").clone();
        lopdf::encryption::encrypt_object(&state, content, &mut sealed).expect("encrypts");
        let sealed = sealed.as_stream().expect("a stream").content.len();
        let sealed = raw.map_or(sealed, <[u8]>::len);
        let index = "900 0 ";
        let held = format!("{index}{sealed}").into_bytes();
        let mut held = lopdf::Stream::new(lopdf::Dictionary::new(), held);
        // `lopdf` writes no object stream, so it is named one once written.
        held.dict.set("Type", name("Packed"));
        held.dict.set("N", 1);
        held.dict.set("First", index.len() as i64);
        let container = doc.add_object(held);
        doc.encrypt(&state).expect("encrypts");
        let stream = doc
            .get_object_mut(content)
            .and_then(lopdf::Object::as_stream_mut);
        let stream = stream.expect("a stream");
        if let Some(raw) = raw {
            stream.content = raw.to_vec();
        }
        assert_eq!(
            stream.content.len(),
            sealed,
            "the length the object stream holds"
        );
        stream
            .dict
            .set("Length", lopdf::Object::Reference((900, 0)));
        let mut bytes = saved(doc);
        let named = bytes
            .windows(6)
            .position(|w| w == b"Packed")
            .expect("the object stream");
        bytes[named..named + 6].copy_from_slice(b"ObjStm");
        let loaded = lopdf::Document::load_mem(&bytes).expect("lopdf loads it");
        let key = |key: &[u8]| {
            loaded
                .trailer
                .get(key)
                .and_then(lopdf::Object::as_reference)
        };
        let root = key(b"Root").expect("a /Root").0;
        let state = loaded.encryption_state.as_ref();
        let encrypt = state.and_then(lopdf::EncryptionState::encrypt_object_id);
        let encrypt = encrypt.expect("an /Encrypt").0;
        let row = [&[2][..], &container.0.to_be_bytes(), &[0, 0]].concat();
        let at = bytes.len();
        let head = format!(
            "999 0 obj\n<< /Type /XRef /Size 1000 /Index [900 1] /W [1 4 2] /Root {root} 0 R \
             /Encrypt {encrypt} 0 R /ID [<30313233343536373839616263646566> \
             <30313233343536373839616263646566>] /Prev {} /Length {} >>\nstream\n",
            loaded.xref_start,
            row.len()
        );
        let end = format!("\nendstream\nendobj\nstartxref\n{at}\n%%EOF\n");
        (
            [&bytes, head.as_bytes(), &row, end.as_bytes()].concat(),
            content,
            root,
            encrypt,
        )
    };
    for (cipher, state) in [("RC4", rc4), ("AES", aes)] {
        let (bytes, content, root, encrypt) = packed(state, None);
        let doc = Document::open_bytes(&bytes, &Profile::default()).expect(cipher);
        assert!(doc.opened_encrypted(), "{cipher}");
        let a = ethos_parser_pdf::extract(&doc, &Profile::default()).expect(cipher);
        assert_eq!(texts(&a), expected, "{cipher}");
        if cipher == "AES" {
            // Bytes that are no ciphertext do not decrypt, and are not read as what they say.
            let (bytes, ..) = packed(state, Some(b"BT /F1 9 Tf (plain) Tj ET"));
            let e = Document::open_bytes(&bytes, &Profile::default()).expect_err("not ciphertext");
            assert!(e.to_string().contains("did not decrypt"), "{e}");
            continue;
        }
        // Written again, its `/Length` naming nothing, its data as far behind its header as the
        // file's first `endstream` is behind byte 0.
        let loaded = lopdf::Document::load_mem(&bytes).expect("lopdf loads it");
        let Some(&lopdf::xref::XrefEntry::Normal { offset, .. }) =
            loaded.reference_table.get(content.0)
        else {
            panic!("the content is at an offset");
        };
        let written = &bytes[offset as usize..];
        let data = written
            .windows(7)
            .position(|w| w == b"stream\n")
            .expect("its data")
            + 7;
        let end = written
            .windows(9)
            .position(|w| w == b"endstream")
            .expect("its end");
        let data = &written[data..end];
        let first = bytes
            .windows(9)
            .position(|w| w == b"endstream")
            .expect("an endstream");
        let head = format!("{} 0 obj\n<< /Length 999 0 R", content.0);
        let tail = " >>\nstream\n";
        let pad = " ".repeat(first - head.len() - tail.len());
        let at = bytes.len();
        let prev = String::from_utf8_lossy(&bytes);
        let prev = prev
            .rsplit("startxref\n")
            .next()
            .and_then(|s| s.lines().next());
        let prev = prev.expect("a startxref").to_string();
        let again = |data: &[u8]| {
            let object = [
                format!("{head}{pad}{tail}").as_bytes(),
                data,
                b"\nendstream\nendobj\n",
            ]
            .concat();
            let table = bytes.len() + object.len();
            let revision = format!(
                "xref\n0 1\n0000000000 65535 f \n{} 1\n{at:010} 00000 n \ntrailer\n<< /Size 1000 \
                 /Root {root} 0 R /Encrypt {encrypt} 0 R /ID [<30313233343536373839616263646566> \
                 <30313233343536373839616263646566>] /Prev {prev} >>\nstartxref\n{table}\n%%EOF\n",
                content.0,
            );
            [bytes.clone(), object, revision.into_bytes()].concat()
        };
        let e = Document::open_bytes(&again(data), &Profile::default()).expect_err("leads nowhere");
        assert!(
            e.to_string()
                .contains("is a stream whose /Length does not resolve to where its data ends"),
            "{e}"
        );
        // A stream with no data at all reads, empty, as in a file that is not encrypted.
        Document::open_bytes(&again(b""), &Profile::default()).expect("no data");
    }
}

/// **A predictor row no file draws is not allocated** (decision #209). `lopdf` fills two rows as
/// wide as `/Columns`, `/Colors` and `/BitsPerComponent` make them before it reads any data, so one
/// of 10^9 in 385 bytes took 2 GB, in a cross-reference, an object or a content stream alike. A
/// stream of no data is the one that shows it: it reads as empty once the rows are there.
#[test]
fn a_predictor_row_wider_than_any_file_draws_is_not_allocated() {
    const WIDEST: u64 = 1 << 20;
    let read = |bytes: &[u8]| {
        Document::open_bytes(bytes, &Profile::default())
            .and_then(|doc| ethos_parser_pdf::extract(&doc, &Profile::default()))
    };
    let parms = |row: &str| format!("/DecodeParms << /Predictor 12 {row} >>");
    let filtered = |filter: &str, data: &[u8], row: &str| {
        let head = format!(
            "4 0 obj\n<< /Filter /{filter} {} /Length {} >>\nstream\n",
            parms(row),
            data.len()
        );
        let body = [head.as_bytes(), data, b"\nendstream\nendobj\n"].concat();
        with_rows("/Contents 4 0 R", &body, &[(4, 0)], &[])
    };
    let content = |row: &str| filtered("FlateDecode", &zlib(b""), row);
    // Large enough to read the two rows a predictor fills, 1 MiB each at most (decision #209).
    let pad = format!("%{}\n", "x".repeat(40_000));
    let held = |row: &str| {
        let body = [
            object_stream(10, 0, "", &parms(row)),
            pad.clone().into_bytes(),
        ]
        .concat();
        with_rows("", &body, &[(10, 0)], &[])
    };
    let section = |row: &str| {
        let bytes = with_rows("", pad.as_bytes(), &[], &[]);
        let at = bytes.len();
        let data = zlib(b"");
        let head = format!(
            "9998 0 obj\n<< /Type /XRef /Size 10000 /W [1 4 2] /Index [] /Filter /FlateDecode {} \
             /Length {} >>\nstream\n",
            parms(row),
            data.len()
        );
        let bytes = [&bytes, head.as_bytes(), &data, b"\nendstream\nendobj\n"].concat();
        with_revision(bytes, "", &format!("/XRefStm {at} "))
    };
    let wide = [
        format!("/Columns {}", WIDEST + 1),
        format!("/Columns {} /Colors 2", WIDEST / 2 + 1),
        format!("/Columns {} /Colors 2 /BitsPerComponent 16", WIDEST / 4 + 1),
        format!("/Columns 0 /Colors {}", WIDEST + 1),
        format!("/Columns {} /Colors 0", WIDEST + 1),
        format!("/Columns {} /Colors -1", WIDEST + 1),
        format!("/Columns {0} /Colors {0}", i64::MAX),
    ];
    for row in &wide {
        let e = read(&content(row)).expect_err(row);
        assert!(e.to_string().contains("did not decode"), "{row}: {e}");
        let e = read(&held(row)).expect_err(row);
        assert!(
            e.to_string().contains("object 10 0 R is in use"),
            "{row}: {e}"
        );
        let e = read(&section(row)).expect_err(row);
        assert!(e.to_string().contains("was not read"), "{row}: {e}");
    }
    // `lopdf` undoes a predictor behind `/LZWDecode` too, and behind no other filter.
    let e = read(&filtered("LZWDecode", b"", &wide[0])).expect_err("LZW");
    assert!(e.to_string().contains("did not decode"), "{e}");
    read(&filtered("ASCII85Decode", b"~>", &wide[0])).expect("ASCII85");
    // Its two rows are read, so a file too small to afford them is refused.
    let at_most = object_stream(10, 0, "", &parms(&format!("/Columns {WIDEST}")));
    let e = read(&with_rows("", &at_most, &[(10, 0)], &[])).expect_err("two rows of 1 MiB");
    assert_eq!(resource_limit(e).0, OPEN_READS);
    for row in [
        format!("/Columns {WIDEST}"),
        format!("/Columns {} /Colors 4 /BitsPerComponent 16", WIDEST / 8),
        // Bytes to a pixel are rounded down before the columns count, as `lopdf` counts them.
        format!("/Columns {} /BitsPerComponent 12", WIDEST * 4 / 5),
        // No row at all: the value is out of PNG's range, or below one.
        "/Columns -9 /Colors 0 /BitsPerComponent 1".to_string(),
        // Not PNG's, and `lopdf` undoes none of it.
        format!("/Predictor 2 /Columns {}", WIDEST + 1),
    ] {
        for bytes in [content(&row), held(&row), section(&row)] {
            read(&bytes).unwrap_or_else(|e| panic!("{row}: {e}"));
        }
    }
}

/// **What the engine does in `lopdf`'s place at open fails where `lopdf` fails** (decision #209):
/// a stream whose `/Length` names nothing has no data, though `lopdf` is given one byte for it, an
/// object stream behind a filter `lopdf` does not decode did not load, and a cross-reference stream
/// whose rows are no byte wide is not read.
#[test]
fn what_lopdf_cannot_read_still_fails_to_open() {
    let open = |bytes: &[u8]| Document::open_bytes(bytes, &Profile::default());
    let stream = b"4 0 obj\n<< /Length 99 0 R >>\nstream\nx\nendstream\nendobj\n";
    let e = open(&with_rows("/Contents 4 0 R", stream, &[(4, 0)], &[])).expect_err("no data");
    assert!(
        e.to_string()
            .contains("4 0 R is a stream whose /Length does not"),
        "{e}"
    );
    let held = "10 0 obj\n<< /Type /ObjStm /N 1 /First 5 /Filter /DCTDecode /Length 6 >>\nstream\n\
                20 0 1\nendstream\nendobj\n";
    let e = open(&with_rows("", held.as_bytes(), &[(10, 0)], &[(20, 10)])).expect_err("held");
    assert_eq!(e.code(), "malformed", "{e}");
    assert!(e.to_string().contains("10 0 R is an object stream"), "{e}");
    let mut narrow = with_rows("", b"", &[], &[]);
    let at = narrow.windows(10).position(|w| w == b"/W [1 4 2]");
    narrow[at.expect("its /W")..][..10].copy_from_slice(b"/W [0 0 0]");
    let e = open(&narrow).expect_err("no width");
    assert!(e.to_string().contains("was not read"), "{e}");
}

/// **An encrypted hybrid file is loaded again as what it is** (decision #207): the section that
/// says what the file's sections say names its `/Encrypt`, and the content only an `/XRefStm` lists
/// is decrypted.
#[test]
fn what_an_encrypted_hybrid_file_hides_is_decrypted() {
    let mut bytes = encrypted_fixture("");
    let text = |bytes: &[u8]| {
        let a = extracted(bytes).expect("reads");
        let runs = runs(&a);
        runs.iter().map(|r| r.text.clone()).collect::<Vec<_>>()
    };
    let expected = text(&bytes);
    let doc = lopdf::Document::load_mem(&bytes).expect("lopdf loads");
    let (number, _) = doc.get_page_contents(doc.get_pages()[&1])[0];
    let Some(&lopdf::xref::XrefEntry::Normal { offset, .. }) = doc.reference_table.get(number)
    else {
        panic!("the page's content is at an offset");
    };
    let find = |bytes: &[u8], what: &str| {
        let at = bytes
            .windows(what.len())
            .rposition(|w| w == what.as_bytes());
        at.expect("it is there")
    };
    let trailer = find(&bytes, "trailer") + "trailer".len()..find(&bytes, "startxref");
    let trailer = String::from_utf8(bytes[trailer].to_vec()).expect("hexadecimal strings");
    let keys = trailer
        .trim()
        .trim_start_matches("<<")
        .trim_end_matches(">>");
    // Object `number` free in the table, and in use in the stream alone.
    let row = find(&bytes, &format!("{offset:010} 00000 n"));
    bytes[row..row + 18].copy_from_slice(b"0000000000 65535 f");
    let stream = bytes.len();
    bytes.extend_from_slice(
        format!(
            "99 0 obj\n<< /Type /XRef /Size 99 /W [1 4 2] /Index [{number} 1] /Length 7 >>\nstream\n"
        )
        .as_bytes(),
    );
    bytes.push(1);
    bytes.extend_from_slice(&offset.to_be_bytes());
    bytes.extend_from_slice(b"\0\0\nendstream\nendobj\n");
    let hybrid = with_revision(bytes, "", &format!("{keys} /XRefStm {stream} "));
    assert_eq!(text(&hybrid), expected);
    assert_eq!(text(&with_revision(hybrid, "", keys)), expected);

    // What is decrypted is read from the bytes the document was loaded from (decision #208). Here
    // they end inside the dictionary of object stream 40, so it did not load; in the file as
    // written that dictionary ends, and says that 41, which the stream holds, is its length.
    let mut bytes = encrypted_fixture("");
    let stream = bytes.len();
    bytes.extend_from_slice(
        b"99 0 obj\n<< /Type /XRef /Size 99 /W [1 4 2] /Index [40 2] /Length 14 >>\nstream\n",
    );
    let rows = bytes.len();
    bytes.extend_from_slice(&[0; 14]);
    bytes.extend_from_slice(b"\nendstream\nendobj\n");
    let section = bytes.len();
    let mut bytes = with_revision(bytes, "", &format!("{keys} /XRefStm {stream} "));
    let at = u32::try_from(bytes.len()).expect("fits").to_be_bytes();
    bytes[rows..rows + 14]
        .copy_from_slice(&[&[1], at.as_slice(), &[0, 0, 2, 0, 0, 0, 40, 0, 0]].concat());
    bytes.extend_from_slice(
        format!(
            "40 0 obj\n<< /Type /ObjStm /N 1 /First 5 /A (\nstartxref\n{section}\n%%EOF\n) \
             /Length 41 0 R >>\nstream\n41 0 99\nendstream\nendobj\n"
        )
        .as_bytes(),
    );
    let e = Document::open_bytes(&bytes, &Profile::default()).expect_err("it did not load");
    assert!(
        e.to_string()
            .contains("object 40 0 R is an object stream the cross-reference table stores"),
        "{e}"
    );
}

/// **A row at byte 0 does not bring back the first object a later revision replaced** (decision
/// #207). `lopdf` reads past the header there and loads the file's first object, after the newer
/// copy: the words a redaction of a Quartz file removed were extracted, exit 0.
#[test]
fn a_row_at_offset_zero_does_not_bring_back_what_a_revision_replaced() {
    let content = |text: &str| {
        let data = format!("BT /F1 24 Tf 72 72 Td ({text}) Tj ET");
        format!("<< /Length {} >>\nstream\n{data}\nendstream", data.len())
    };
    let bytes = pdf_from_objects(&[
        content("Old words").into_bytes(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 144] /Contents 1 0 R /Resources << /Font \
          << /F1 4 0 R >> >> >>"
            .to_vec(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
    ]);
    let root = "/Root 5 0 R ";
    let bytes = with_revision(bytes, "9 1\n0000000000 00000 n \n", root);
    let text = |bytes: &[u8]| runs(&extracted(bytes).expect("reads"))[0].text.clone();
    assert_eq!(text(&bytes), "Old words");
    let replaced = with_object(bytes, 1, &content("New words"), root);
    assert_eq!(text(&replaced), "New words");
}

/// **A copy of a hybrid file names no cross-reference stream it does not hold** (decision #207).
/// `lopdf` removes the `/XRefStm` it follows, and follows none without a `/Prev`: the overlay of
/// such a file kept the key, which pointed into other bytes. The copy keeps the table the file has,
/// where `lopdf` loaded it again under a cross-reference stream.
#[test]
fn the_overlay_of_a_hybrid_file_of_one_section_opens() {
    let objects = pdf_from_objects(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 144] /Annots [4 0 R] >>".to_vec(),
    ]);
    let note = "<< /Type /Annot /Subtype /Text /Rect [0 0 9 9] /Contents (the stored note) >>";
    let (two, _) = with_hybrid_revision(objects.clone(), 4, note, true);
    // The first section's rows moved into the second, which then needs no `/Prev`.
    let text = String::from_utf8_lossy(&objects).into_owned();
    let (_, table) = text.split_once("xref\n").expect("a table");
    let (table, _) = table.split_once("trailer").expect("its trailer");
    let in_one = |two: &[u8], table: &str| {
        let at = two.windows(5).rposition(|w| w == b"xref\n").expect("xref");
        let at = two[..at]
            .windows(5)
            .rposition(|w| w == b"xref\n")
            .expect("the table");
        let end = String::from_utf8_lossy(&two[at..]).replace("0 1\n0000000000 65535 f \n", table);
        let (before, after) = end.split_once("/Prev ").expect("its /Prev");
        let after = after.trim_start_matches(|c: char| c.is_ascii_digit());
        [&two[..at], before.as_bytes(), after.as_bytes()].concat()
    };
    let one = in_one(&two, table);
    // `lopdf` reads no stream such a trailer names, so one whose every object the table frees leads
    // nowhere, a length of its own included (decision #208).
    let free = "0000000000 65535 f ";
    let freed = format!("{table}4 1\n{free}\n8 1\n{free}\n");
    let direct = format!("/N 1 /First 4 /Length {} >>", "4 0 ".len() + note.len());
    let indirect = format!("{:1$}>>", "/First 4 /Length 4 0 R", direct.len() - 2);
    let at = two
        .windows(direct.len())
        .position(|w| w == direct.as_bytes());
    let mut own = two.clone();
    own.splice(at.expect("8").., []);
    own.extend_from_slice(indirect.as_bytes());
    own.extend_from_slice(&two[own.len()..]);
    extracted(&in_one(&own, &freed)).expect("reads");

    let profile = Profile::default();
    let holds = |bytes: &[u8]| {
        let a = extracted(bytes).expect("reads");
        let json = serde_json::to_string(&a).expect("json");
        assert!(json.contains("the stored note"));
    };
    let overlay = |bytes: &[u8]| {
        let a = extracted(bytes).expect("reads");
        let doc = Document::open_bytes(bytes, &profile).expect("opens");
        ethos_parser_pdf::build_overlay(&doc, &a, &profile).expect("overlays")
    };
    holds(&one);
    let copy = overlay(&one);
    holds(&copy);
    assert!(copy.windows(6).any(|w| w == b"\nxref\n"), "a table");
    assert!(!copy.windows(6).any(|w| w == b"/First"), "no object stream");
    // A key that adds nothing, here the table itself, has `lopdf` load the file once.
    let (_, at) = text.rsplit_once("startxref\n").expect("a startxref");
    let at = at.lines().next().expect("its offset");
    let once = text.replace("trailer\n<<", &format!("trailer\n<< /XRefStm {at}"));
    extracted(&overlay(once.as_bytes())).expect("the copy reads");
}

/// **A `/Contents` or `/ToUnicode` whose `/Length` is wrong is refused, not read as absent**
/// (decision #207). `lopdf` loads a stream whose data does not end at `endstream` where `/Length`
/// says as its bare dictionary: the page read as blank, `complete`, and the font's codes as the
/// letters its encoding gives, which its map denies. A font no string is shown with decides
/// nothing.
#[test]
fn a_content_stream_or_tounicode_of_the_wrong_length_is_refused() {
    let stream = |data: &str, length: usize| {
        format!("<< /Length {length} >>\nstream\n{data}\nendstream").into_bytes()
    };
    let map = "begincmap\n1 beginbfchar\n<41> <005A>\nendbfchar\nendcmap";
    let document = |draw: &str, content_off: usize, map_off: usize| {
        pdf_from_objects(&[
            b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 144] /Resources << /Font << /F1 5 0 R \
              /F2 7 0 R >> >> /Contents 4 0 R >>"
                .to_vec(),
            stream(draw, draw.len() - content_off),
            b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /ToUnicode 6 0 R >>".to_vec(),
            stream(map, map.len() - map_off),
            b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
        ])
    };
    let shown = "BT /F1 24 Tf 72 72 Td (A) Tj ET";
    let other = "BT /F2 24 Tf 72 72 Td (A) Tj ET";
    for (draw, content_off, map_off, expected) in [
        (shown, 0, 0, Ok("Z")),
        (
            shown,
            5,
            0,
            Err("/Contents names 4 0 R, which the cross-reference table lists"),
        ),
        (
            shown,
            0,
            5,
            Err("font /F1's /ToUnicode did not load as a stream"),
        ),
        (other, 0, 5, Ok("A")),
    ] {
        let read = extracted(&document(draw, content_off, map_off));
        match (read, expected) {
            (Ok(a), Ok(text)) => assert_eq!(runs(&a)[0].text, text),
            (Err(e), Err(detail)) => assert!(e.to_string().contains(detail), "{e}"),
            (read, expected) => panic!("{expected:?}, and read {:?}", read.map(|_| ())),
        }
    }
    // A `/Length` two references away, which `lopdf` takes unchecked: right, then short.
    let page = |contents: &str| {
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 144] /Resources << /Font << /F1 7 0 R >> \
             >> /Contents {contents} >>"
        )
    };
    let far = |length: usize| {
        let content = format!("<< /Length 8 0 R >>\nstream\n{shown}\nendstream");
        let bytes = with_object(document(shown, 0, 0), 4, &content, "");
        let bytes = with_object(bytes, 8, "9 0 R", "");
        with_object(bytes, 9, &length.to_string(), "")
    };
    assert_eq!(
        runs(&extracted(&far(shown.len())).expect("reads"))[0].text,
        "Z"
    );
    let e = Document::open_bytes(&far(shown.len() - 5), &Profile::default())
        .expect_err("a length that ends in the content");
    assert!(
        e.to_string()
            .contains("object 4 0 R is a stream whose /Length does not resolve"),
        "{e}"
    );
    // And a `/Contents` two references away from a stream of the wrong length.
    let bytes = with_object(document(shown, 5, 0), 8, "4 0 R", "");
    let e = extracted(&with_object(bytes, 3, &page("8 0 R"), "")).expect_err("no stream");
    assert!(e.to_string().contains("/Contents names 4 0 R"), "{e}");
}

/// **A page this reader would read otherwise than a renderer is refused** (review 2026-09-26).
/// Renderers end a token with its `/Contents` stream and read a filtered inline image's data
/// to its filter's end. This reader joined the streams with `\n` and ended the data at the first
/// `EI` window, so a hex string split across two streams, or text after a false `EI` inside
/// ASCII85 data, was extracted where Ghostscript draws nothing, and `tag` then made it drawn.
#[test]
fn a_page_read_otherwise_than_a_renderer_reads_it_is_refused() {
    let two_streams = |first: &[u8], second: &[u8]| {
        let original = std::fs::read(engine_fx("measured-ink-box")).expect("fixture readable");
        let mut doc = lopdf::Document::load_mem(&original).expect("lopdf loads");
        let page = doc.get_pages()[&1];
        let ids: Vec<lopdf::Object> = [first, second]
            .iter()
            .map(|c| {
                let stream = lopdf::Stream::new(lopdf::Dictionary::new(), c.to_vec());
                lopdf::Object::Reference(doc.add_object(stream))
            })
            .collect();
        doc.get_dictionary_mut(page)
            .expect("the page")
            .set("Contents", ids);
        let mut out = Vec::new();
        doc.save_to(&mut out).expect("saves");
        out
    };
    let e = extracted(&two_streams(
        b"BT /F1 24 Tf 72 72 Td <4D65",
        b"6173> Tj ET\n",
    ))
    .expect_err("a hex string cut by the end of its stream");
    assert_eq!(e.code(), "malformed", "{e}");
    assert!(
        e.to_string()
            .contains("stream 1 of the page's /Contents ends inside a string"),
        "{e}"
    );
    // An operation or a dictionary divided between its tokens reads, as the IRS forms divide them.
    extracted(&two_streams(b"BT /F1 24 Tf 72 72 Td (Meas)", b"Tj ET\n"))
        .expect("an operand carried into the next stream reads");
    extracted(&two_streams(
        b"/Artifact <</MCID ",
        b"0 >>BDC EMC BT /F1 24 Tf 72 72 Td (Meas) Tj ET\n",
    ))
    .expect("a dictionary divided between its tokens reads");

    let image = |filter: &str, data: &[u8]| {
        let mut c =
            format!("q 9 0 0 9 0 0 cm BI /W 1 /H 1 /BPC 8 /CS /G /F {filter} ID ").into_bytes();
        c.extend_from_slice(data);
        c.extend_from_slice(b" EI Q\n");
        c.extend_from_slice(MEASURED);
        with_content(&c, None)
    };
    let deflated = zlib(b"\x80");
    let cut = &deflated[..deflated.len() / 2];
    for (filter, data, reads) in [
        ("/A85", &b"z~>"[..], true),
        ("/A85", b"zzz", false),
        ("[/A85]", b"zzz", false),
        ("/AHx", b"80>", true),
        ("/AHx", b"80", false),
        ("/Fl", &deflated[..], true),
        ("/Fl", cut, false),
    ] {
        let result = extracted(&image(filter, data));
        if reads {
            result.unwrap_or_else(|e| panic!("{filter} {data:?}: {e}"));
        } else {
            let e = result.expect_err(filter);
            assert_eq!(e.code(), "malformed", "{filter}: {e}");
            assert!(
                e.to_string()
                    .contains("does not end where its EI window was found"),
                "{filter}: {e}"
            );
        }
    }
}

/// **One operation holding the ends of many `/Contents` streams is read for all of them at once,
/// and the first stream ending inside a string is the one named.** Here a `TJ` array runs across
/// five streams; the first three end between its strings and the fourth inside one.
#[test]
fn every_stream_ending_inside_one_operation_is_read_and_the_first_cut_named() {
    let streams = |contents: &[&[u8]]| {
        let original = std::fs::read(engine_fx("measured-ink-box")).expect("fixture readable");
        let mut doc = lopdf::Document::load_mem(&original).expect("lopdf loads");
        let page = doc.get_pages()[&1];
        let ids: Vec<lopdf::Object> = contents
            .iter()
            .map(|c| {
                let stream = lopdf::Stream::new(lopdf::Dictionary::new(), c.to_vec());
                lopdf::Object::Reference(doc.add_object(stream))
            })
            .collect();
        doc.get_dictionary_mut(page)
            .expect("the page")
            .set("Contents", ids);
        let mut out = Vec::new();
        doc.save_to(&mut out).expect("saves");
        out
    };
    let head: [&[u8]; 3] = [b"BT /F1 24 Tf 72 72 Td [", b"(Me) -20", b" <61> (s)"];
    let e = extracted(&streams(&[
        head[0],
        head[1],
        head[2],
        b"<75",
        b"72> ] TJ ET\n",
    ]))
    .expect_err("a hex string cut by the end of the fourth stream");
    assert_eq!(e.code(), "malformed", "{e}");
    assert!(
        e.to_string()
            .contains("stream 4 of the page's /Contents ends inside a string"),
        "{e}"
    );
    extracted(&streams(&[head[0], head[1], head[2], b"<7572> ] TJ ET\n"]))
        .expect("every stream ends between the array's strings");
}

/// **A `FlateDecode` stream cut short, or corrupt, is refused by name**, where `lopdf` inflates
/// what came before the damage and returns it as a success.
#[test]
fn a_flate_stream_that_does_not_reach_its_end_is_refused_by_name() {
    let whole = zlib(MEASURED);
    let cut: Deflater = |bytes| {
        let z = zlib(bytes);
        z[..z.len() / 2].to_vec()
    };
    assert!(whole.len() > 10, "the stream is long enough to cut");

    let e = extracted(&with_content(MEASURED, Some(cut))).expect_err("refused, not read in part");
    assert_eq!(e.code(), "malformed", "{e}");
    let message = e.to_string();
    assert!(
        message.starts_with("malformed content stream: page 1, stream "),
        "{message}"
    );
    assert!(message.contains("without reaching its end"), "{message}");

    // The control: the same page deflated whole reads exactly as the uncompressed page does.
    let texts = |a: &ExtractArtifact| runs(a).iter().map(|r| r.text.clone()).collect::<Vec<_>>();
    let plain = extracted(&with_content(MEASURED, None)).expect("plain reads");
    let deflated = extracted(&with_content(MEASURED, Some(zlib))).expect("deflated reads");
    assert_eq!(texts(&deflated), texts(&plain));
    assert_eq!(texts(&plain), ["Measured"]);
}

/// **A wrong check over whole deflate data still reads.** `lopdf` returns the whole page for it,
/// which is why its inflater tolerates it, so refusing it would refuse a page nothing was lost
/// from. The writer, which re-serialises the stream, is the stricter of the two.
#[test]
fn a_whole_flate_stream_with_a_wrong_check_still_reads() {
    let wrong_check: Deflater = |bytes| {
        let mut z = zlib(bytes);
        let last = z.len() - 1;
        z[last] ^= 0xff;
        z
    };
    let a = extracted(&with_content(MEASURED, Some(wrong_check))).expect("reads");
    assert_eq!(
        runs(&a).iter().map(|r| r.text.as_str()).collect::<Vec<_>>(),
        ["Measured"]
    );
}

/// `with_content(stream, None)` with `/Filter` set to `filter` over the stream's bytes as written.
fn under(filter: impl Into<lopdf::Object>, stream: &[u8]) -> Vec<u8> {
    let mut doc = lopdf::Document::load_mem(&with_content(stream, None)).expect("loads");
    let id = doc.get_page_contents(doc.get_pages()[&1])[0];
    doc.get_object_mut(id)
        .and_then(lopdf::Object::as_stream_mut)
        .expect("the page's stream")
        .dict
        .set("Filter", filter);
    let mut out = Vec::new();
    doc.save_to(&mut out).expect("saves");
    out
}

/// **A content stream whose filter does not decode is refused by name**, where `lopdf`'s
/// `get_page_content` fell back to the stream's raw bytes: operators under `/ASCIIHexDecode`, a
/// standard filter `lopdf` does not implement, or under a name no standard defines, read as text
/// no viewer draws. A filter that decodes still reads: the whole-deflate control above.
#[test]
fn a_content_stream_whose_filter_does_not_decode_is_refused_by_name() {
    for filter in ["ASCIIHexDecode", "NoSuchDecode"] {
        let e = extracted(&under(filter, MEASURED)).expect_err("refused, not read as raw bytes");
        assert_eq!(e.code(), "unsupported", "{e}");
        assert!(
            e.to_string()
                .contains(&format!("the filter chain [/{filter}] did not decode")),
            "{e}"
        );
    }
}

/// `with_content(stream, None)` with the page's stream holding the `entries`, built by a closure
/// that may add the objects they name.
fn with_entries(
    stream: &[u8],
    entries: impl FnOnce(&mut lopdf::Document) -> Vec<(&'static str, lopdf::Object)>,
) -> Vec<u8> {
    let mut doc = lopdf::Document::load_mem(&with_content(stream, None)).expect("loads");
    let entries = entries(&mut doc);
    let id = doc.get_page_contents(doc.get_pages()[&1])[0];
    let page_stream = doc
        .get_object_mut(id)
        .and_then(lopdf::Object::as_stream_mut)
        .expect("the page's stream");
    for (key, value) in entries {
        page_stream.dict.set(key, value);
    }
    let mut out = Vec::new();
    doc.save_to(&mut out).expect("saves");
    out
}

fn name(s: &str) -> lopdf::Object {
    lopdf::Object::Name(s.as_bytes().to_vec())
}

/// Whether `bytes` read as [`MEASURED`]'s one run.
fn reads_measured(bytes: &[u8]) -> bool {
    extracted(bytes).is_ok_and(|a| runs(&a).iter().map(|r| r.text.as_str()).eq(["Measured"]))
}

/// **A stream's `/Filter` may be an indirect object** (decision #111), whatever it names, however
/// many references lead to it, and in an array or as its members. `lopdf` reads none of these, and a
/// page's content under one was refused.
#[test]
fn an_indirect_filter_is_read_through_its_reference() {
    use lopdf::Object::{Array, Reference};
    let flate = zlib(MEASURED);
    let a85 = ascii85(&flate);
    let reads = |stream: &[u8], filter: fn(&mut lopdf::Document) -> lopdf::Object| {
        reads_measured(&with_entries(stream, |doc| vec![("Filter", filter(doc))]))
    };
    assert!(reads(&flate, |doc| Reference(
        doc.add_object(name("FlateDecode"))
    )));
    assert!(reads(&flate, |doc| {
        let held = doc.add_object(name("FlateDecode"));
        Reference(doc.add_object(Reference(held)))
    }));
    assert!(reads(&flate, |doc| Array(vec![Reference(
        doc.add_object(name("FlateDecode"))
    )])));
    assert!(reads(&a85, |doc| Reference(doc.add_object(Array(vec![
        name("ASCII85Decode"),
        name("FlateDecode"),
    ])))));
    assert!(reads(&a85, |doc| {
        let a85 = Reference(doc.add_object(name("ASCII85Decode")));
        let flate = Reference(doc.add_object(name("FlateDecode")));
        Reference(doc.add_object(Array(vec![a85, flate])))
    }));

    // Eight filters are read through a reference, the most that is.
    let mut eight = MEASURED.to_vec();
    for _ in 0..8 {
        eight = ascii85(&eight);
    }
    assert!(reads(&eight, |doc| Reference(
        doc.add_object(Array(vec![name("ASCII85Decode"); 8]))
    )));
}

/// **What a filter cannot be stays as written, and is refused**: a reference to nothing, to itself or
/// to another kind of object, and an array holding one, or one too long to copy onto every stream
/// naming it, as a name too long to is. A name of the longest length copied is read as a name.
#[test]
fn an_indirect_filter_that_is_not_one_stays_refused() {
    use lopdf::Object::{Array, Integer, Reference};
    let flate = zlib(MEASURED);
    let refused = |filter: fn(&mut lopdf::Document) -> lopdf::Object| {
        let bytes = with_entries(&flate, |doc| vec![("Filter", filter(doc))]);
        let e = extracted(&bytes).expect_err("refused");
        assert_eq!(e.code(), "unsupported", "{e}");
        assert!(
            e.to_string()
                .contains("/Filter is not a name or an array of names"),
            "{e}"
        );
    };
    refused(|_| Reference((9999, 0)));
    refused(|doc| {
        let id = doc.new_object_id();
        doc.objects.insert(id, Reference(id));
        Reference(id)
    });
    refused(|doc| Reference(doc.add_object(Integer(1))));
    refused(|doc| {
        Reference(doc.add_object(Array(vec![name("FlateDecode"), Reference((9999, 0))])))
    });
    refused(|doc| Reference(doc.add_object(Array(vec![Array(vec![name("FlateDecode")])]))));
    refused(|doc| Reference(doc.add_object(Array(vec![name("ASCII85Decode"); 9]))));
    refused(|doc| Reference(doc.add_object(name(&"x".repeat(33)))));

    let e = extracted(&with_entries(&flate, |doc| {
        vec![("Filter", Reference(doc.add_object(name(&"x".repeat(32)))))]
    }))
    .expect_err("no such filter");
    assert!(e.to_string().contains("did not decode"), "{e}");
}

/// **A stream's `/DecodeParms` may be an indirect object too** (decision #111), which `lopdf` reads
/// as no parameters, so a predictor stays on the page's content, unnoticed. Only what a filter's
/// parameters can be is copied.
#[test]
fn indirect_decode_parms_are_read_through_their_reference() {
    use lopdf::Object::{Boolean, Dictionary, Integer, Reference, String as Text};
    // One row under PNG's Sub: each byte less the one before it.
    let mut row = vec![1u8];
    let before = std::iter::once(&0u8).chain(MEASURED);
    row.extend(MEASURED.iter().zip(before).map(|(b, a)| b.wrapping_sub(*a)));
    let stream = zlib(&row);
    let columns = i64::try_from(MEASURED.len()).expect("short");
    let parms = |more: &[(&str, lopdf::Object)]| {
        let mut dict = lopdf::Dictionary::new();
        dict.set("Predictor", Integer(11));
        dict.set("Columns", Integer(columns));
        for (key, value) in more {
            dict.set(*key, value.clone());
        }
        Dictionary(dict)
    };
    let reads = |held: lopdf::Object| {
        reads_measured(&with_entries(&stream, |doc| {
            let held = doc.add_object(held);
            vec![
                ("Filter", name("FlateDecode")),
                ("DecodeParms", Reference(held)),
            ]
        }))
    };
    assert!(reads(parms(&[])));
    assert!(reads(parms(&[("EarlyChange", Boolean(true))])));

    let long = "k".repeat(33);
    assert!(reads(parms(&[(&long[1..], Integer(1))])));
    assert!(!reads(parms(&[(&long, Integer(1))])));
    assert!(!reads(parms(&[(
        "Other",
        Text(b"x".to_vec(), lopdf::StringFormat::Literal)
    )])));

    let entries = |n: usize| {
        let more: Vec<_> = ["a", "b", "c", "d", "e", "f", "g"][..n]
            .iter()
            .map(|key| (*key, Integer(1)))
            .collect();
        parms(&more)
    };
    assert!(reads(entries(6)));
    assert!(!reads(entries(7)));
}

/// ASCII85 (PDF 32000-1 §7.4.3), closed by its `~>` marker.
fn ascii85(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    for chunk in bytes.chunks(4) {
        let mut word = [0u8; 4];
        word[..chunk.len()].copy_from_slice(chunk);
        let mut n = u32::from_be_bytes(word);
        let mut digits = [0u8; 5];
        for d in digits.iter_mut().rev() {
            *d = b'!' + (n % 85) as u8;
            n /= 85;
        }
        out.extend_from_slice(&digits[..=chunk.len()]);
    }
    out.extend_from_slice(b"~>");
    out
}

/// **`FlateDecode` after another filter is checked as a first one is** (review 2026-09-26).
/// `lopdf` returns a truncated inflate's partial output as a success wherever the filter sits, and
/// only a first filter's deflate data was checked: a page under `[/ASCII85Decode /FlateDecode]`
/// whose deflate data stops at a flush point read as the text before it, `complete`. The same
/// chain whole still reads.
#[test]
fn a_flate_stream_after_another_filter_that_does_not_reach_its_end_is_refused() {
    use std::io::Write;
    // `Measured`, flushed, and nothing after: whole blocks that decode to the line, and no end.
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    z.write_all(MEASURED).expect("in memory");
    z.flush().expect("in memory");
    let cut = z.get_ref().clone();
    let chain = || lopdf::Object::Array(vec!["ASCII85Decode".into(), "FlateDecode".into()]);

    let e = extracted(&under(chain(), &ascii85(&cut))).expect_err("refused, not read in part");
    assert_eq!(e.code(), "malformed", "{e}");
    assert!(e.to_string().contains("without reaching its end"), "{e}");

    let whole = extracted(&under(chain(), &ascii85(&zlib(MEASURED)))).expect("reads");
    assert_eq!(
        runs(&whole)
            .iter()
            .map(|r| r.text.as_str())
            .collect::<Vec<_>>(),
        ["Measured"]
    );
}

// -------------------------------------------------------------------------------------------
// The other two filters that decode in part (decision #180)
// -------------------------------------------------------------------------------------------

/// Numbered lines, so a decode cut short is visibly short rather than empty or whole.
fn numbered_lines(n: usize) -> Vec<u8> {
    (0..n)
        // The y coordinate wraps every twenty lines, so a page of hundreds — which decision #183
        // needs, to reach the size where the backend returns a stream short — stays on the page
        // and does not run the subtraction below zero. The first twenty are unchanged.
        .map(|i| {
            format!(
                "BT /F1 12 Tf 72 {} Td (Line {i:02}) Tj ET\n",
                130 - 6 * (i % 20)
            )
        })
        .collect::<String>()
        .into_bytes()
}

/// LZW as PDF 32000-1 §7.4.4 and `lopdf` read it: MSB-first, 9-bit start, early change.
///
/// `weezl`'s own encoder rather than one written here, so the bytes are produced by the library
/// that decodes them and a round trip proves nothing about this test's arithmetic.
fn lzw(bytes: &[u8]) -> Vec<u8> {
    weezl::encode::Encoder::with_tiff_size_switch(weezl::BitOrder::Msb, 8)
        .encode(bytes)
        .expect("in memory")
}

/// **An `/ASCII85Decode` content stream corrupt part way is refused, not read in part** (decision
/// #180). One byte outside the 85 characters ends `lopdf`'s `decode_ascii85` loop
/// (`object.rs:1085`) and everything after it is dropped, returned as a success — so a twenty-line
/// page read as four lines, `complete`, with no limitation. The same chain whole still reads, and
/// so does a stream whose end-of-data marker is followed by whitespace, where `lopdf` stops at the
/// marker and loses nothing.
#[test]
fn an_ascii85_stream_corrupt_part_way_is_refused() {
    let body = numbered_lines(20);
    let whole = ascii85(&body);

    let a = extracted(&under("ASCII85Decode", &whole)).expect("the control reads");
    assert_eq!(runs(&a).len(), 20, "the control, undamaged");

    let mut damaged = whole.clone();
    let at = whole.len() / 5;
    damaged[at] = 0;
    // The control for the control: `lopdf` reads this as a short page rather than refusing it,
    // which is the defect this refusal closes.
    let lenient = lopdf::Document::load_mem(&under("ASCII85Decode", &damaged)).expect("loads");
    // `get_page_content` returns the joined bytes and no status: a partial decode and a whole
    // one are the same type, which is the shape of the defect.
    let partial = lenient.get_page_content(lenient.get_pages()[&1]);
    assert!(
        partial.len() < body.len(),
        "lopdf kept {} of {} bytes",
        partial.len(),
        body.len()
    );

    let e = extracted(&under("ASCII85Decode", &damaged)).expect_err("refused, not read in part");
    assert_eq!(e.code(), "malformed", "{e}");
    assert!(e.to_string().contains("without reaching its end"), "{e}");

    // **Not refused:** a trailing newline after `~>`. `lopdf` strips the marker only when it is
    // the last two bytes, so here it stops at the `~` instead — after every data byte, so the page
    // is whole and refusing it would take a readable document down.
    let mut trailing = whole.clone();
    trailing.push(b'\n');
    let a = extracted(&under("ASCII85Decode", &trailing)).expect("reads, nothing lost");
    assert_eq!(
        runs(&a).len(),
        20,
        "a marker followed by whitespace loses nothing"
    );
}

/// **An `/LZWDecode` content stream that does not reach its end-of-data code is refused**
/// (decision #180). `lopdf`'s `decompress_lzw_loop` (`object.rs:1013`) logs `weezl`'s error and
/// returns the partial output as a success. The tokeniser refuses the cut when it lands inside an
/// operation; the cut this test takes lands **between** two operations, where nothing did — a
/// twenty-line page read as nineteen, `complete`, with no limitation.
#[test]
fn an_lzw_stream_that_does_not_reach_its_end_is_refused() {
    let body = numbered_lines(20);
    let codes = lzw(&body);

    let a = extracted(&under("LZWDecode", &codes)).expect("the control reads");
    assert_eq!(runs(&a).len(), 20, "the control, undamaged");

    // **Not refused:** a stream of no bytes at all. `lopdf` runs its decoder on it and returns
    // nothing, which is a page that draws nothing rather than a page cut short — the one input
    // where "no end-of-data code" is not a loss, and the branch that says so.
    let empty = extracted(&under("LZWDecode", b"")).expect("an empty stream draws nothing");
    assert!(runs(&empty).is_empty(), "and draws nothing");

    // The longest truncation `lopdf` decodes to a short page that still ends between two
    // operations. Searched rather than written down: where the bit stream ends is `weezl`'s
    // business, and a magic constant would rot under a patch bump.
    let silent = (20..codes.len())
        .rev()
        .find_map(|cut| {
            let bytes = under("LZWDecode", &codes[..cut]);
            let doc = lopdf::Document::load_mem(&bytes).ok()?;
            let partial = doc.get_page_content(doc.get_pages()[&1]);
            (partial.len() < body.len() && partial.ends_with(b"ET\n")).then_some(cut)
        })
        .expect("a truncation that loses operations without landing inside one");

    let e =
        extracted(&under("LZWDecode", &codes[..silent])).expect_err("refused, not read in part");
    assert_eq!(e.code(), "malformed", "{e}");
    assert!(e.to_string().contains("without reaching its end"), "{e}");
}

/// **`Cargo.lock` resolves one `weezl`, so the checker and the decoder cannot disagree** (decision
/// #180).
///
/// `tagging::lzw_reaches_its_end` asks `weezl` whether a stream reached its end-of-data code, and
/// `lopdf` decodes that stream with `weezl` too. Two resolved versions would let the checker
/// refuse a stream the decoder reads, or pass one it truncates, and the refusal would be about the
/// wrong thing. One entry in the lock file is what makes them the same decoder; this is the guard
/// that says so, in the shape `contract_invariants.rs` guards the backend's own version.
#[test]
fn the_lock_file_resolves_one_weezl_for_the_checker_and_the_decoder() {
    let lock = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("repo root")
        .join("Cargo.lock");
    let text = std::fs::read_to_string(&lock).unwrap_or_else(|e| panic!("{}: {e}", lock.display()));
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let versions: Vec<&str> = lines
        .windows(2)
        .filter(|pair| pair[0] == "name = \"weezl\"")
        .filter_map(|pair| {
            pair[1]
                .strip_prefix("version = \"")
                .and_then(|v| v.strip_suffix('"'))
        })
        .collect();
    assert_eq!(
        versions.len(),
        1,
        "Cargo.lock holds {} `weezl` entries ({versions:?}). The LZW check and `lopdf`'s LZW \
         decoder must be the same decoder, or a refusal is about a decode nobody performed.",
        versions.len()
    );
}

// -------------------------------------------------------------------------------------------
// A failed check that cuts the stream short is declared (decision #183)
// -------------------------------------------------------------------------------------------

/// `body` deflated with a zlib header and a **wrong** Adler-32 trailer.
fn wrong_check(body: &[u8]) -> Vec<u8> {
    let mut bad = zlib(body);
    *bad.last_mut().expect("a zlib stream has a trailer") ^= 0xff;
    bad
}

/// **A `FlateDecode` content stream the backend returns short of a failed Adler-32 check is
/// declared** (decision #183), and one it returns whole is not.
///
/// `lopdf`'s zlib reader drops the output of the read that fails the check and retries raw deflate
/// only where no read before it returned bytes, so a small stream failing its check comes back
/// whole and a large one comes back cut — silently, at exit 0, `complete`, with the page's tail
/// simply absent. Decision #180 refuses a stream whose data does not reach its end; this one's
/// data does, so the bytes are kept and the artifact says what happened.
///
/// Both halves are asserted because the discrimination is the whole design: a declaration that
/// fired on every failed check would be claiming a loss on documents that lost nothing.
#[test]
fn a_content_stream_cut_short_by_its_failed_check_is_declared() {
    // Where `lopdf` stops returning the whole stream is a property of `flate2`'s buffering, so it
    // is searched, not written down: the smallest page here whose runs come back short.
    let short = (1..=40)
        .map(|k| k * 50)
        .find_map(|n| {
            let body = numbered_lines(n);
            let a = extracted(&under("FlateDecode", &wrong_check(&body))).ok()?;
            (runs(&a).len() < n).then_some((n, a))
        })
        .expect("some page size comes back short of a failed check");
    let (lines, artifact) = short;

    let codes = codes_of(&artifact);
    assert!(
        codes.contains(&ethos_parser_pdf::limitations::CONTENT_STREAM_CHECK_FAILED_SHORT),
        "a page read short of a failed check must say so: {codes:?}"
    );
    let detail = artifact
        .assurance
        .limitations
        .iter()
        .find(|l| l.code == ethos_parser_pdf::limitations::CONTENT_STREAM_CHECK_FAILED_SHORT)
        .map(|l| l.detail.clone())
        .expect("the limitation carries its detail");
    assert!(
        detail.starts_with("1 content stream(s)"),
        "one stream, counted: {detail}"
    );
    assert!(
        detail.contains("fewer byte(s) of decoded content"),
        "and the bytes the backend did not return: {detail}"
    );

    // **The same page with a sound check reads whole and declares nothing**, so the declaration is
    // about the check and not about the size.
    let whole = extracted(&under("FlateDecode", &zlib(&numbered_lines(lines)))).expect("reads");
    assert_eq!(runs(&whole).len(), lines, "the control, check passing");
    assert!(
        !codes_of(&whole)
            .contains(&ethos_parser_pdf::limitations::CONTENT_STREAM_CHECK_FAILED_SHORT),
        "a sound stream declares nothing: {:?}",
        codes_of(&whole)
    );

    // **And a small stream whose check also fails is NOT declared**, because `lopdf`'s retry
    // returns it whole: nothing was lost, so there is nothing to say.
    let small = extracted(&under("FlateDecode", &wrong_check(MEASURED))).expect("reads");
    assert_eq!(
        runs(&small)
            .iter()
            .map(|r| r.text.as_str())
            .collect::<Vec<_>>(),
        ["Measured"],
        "the retry returned the whole stream"
    );
    assert!(
        !codes_of(&small)
            .contains(&ethos_parser_pdf::limitations::CONTENT_STREAM_CHECK_FAILED_SHORT),
        "a failed check that lost nothing declares nothing: {:?}",
        codes_of(&small)
    );
}

/// **A stream cut short by its failed check is counted once, however often it is read**
/// (decision #183 counts streams): drawn by two pages, or on a page dense enough to be read again
/// alone, it is one stream, declared as a page drawing it once declares it. The failure this
/// catches: a stream counted, and its bytes added, for every reading of it.
#[test]
fn a_stream_cut_short_by_its_failed_check_is_counted_once() {
    let detail = |bytes: &[u8]| {
        let a = extracted(bytes).expect("reads");
        a.assurance
            .limitations
            .iter()
            .find(|l| l.code == ethos_parser_pdf::limitations::CONTENT_STREAM_CHECK_FAILED_SHORT)
            .map(|l| l.detail.clone())
            .expect("declared")
    };
    // `n`, a line apart: wherever the backend cuts the stream, what it keeps is whole operations.
    let page = under("FlateDecode", &wrong_check(&b"n\n".repeat(50_000)));
    let once = detail(&page);
    assert!(once.starts_with("1 content stream(s)"), "{once}");

    // The same stream drawn by a second page.
    let mut doc = lopdf::Document::load_mem(&page).expect("loads");
    let first = doc.get_pages()[&1];
    let copy = doc.get_dictionary(first).expect("the page").clone();
    let second = doc.add_object(copy);
    let parent = doc
        .get_dictionary(first)
        .and_then(|d| d.get(b"Parent"))
        .and_then(lopdf::Object::as_reference)
        .expect("a parent");
    let pages = doc
        .get_object_mut(parent)
        .and_then(lopdf::Object::as_dict_mut)
        .expect("the page tree");
    pages.set(
        "Kids",
        vec![
            lopdf::Object::Reference(first),
            lopdf::Object::Reference(second),
        ],
    );
    pages.set("Count", 2);
    let mut shared = Vec::new();
    doc.save_to(&mut shared).expect("saves");
    assert_eq!(detail(&shared), once, "two pages, one stream");

    // Past the parallel pass's allowance, so the page is read twice.
    let dense = detail(&under("FlateDecode", &wrong_check(&b"n\n".repeat(400_000))));
    assert!(dense.starts_with("1 content stream(s)"), "{dense}");
}

/// **An empty filter array is no filter** (review 2026-09-26): the stream's own bytes are the
/// page, as Ghostscript and qpdf read them. `lopdf` decodes an empty chain to no bytes at all, and
/// the page read as blank and `complete`.
#[test]
fn an_empty_filter_array_reads_the_streams_own_bytes() {
    let a = extracted(&under(lopdf::Object::Array(Vec::new()), MEASURED)).expect("reads");
    assert_eq!(
        runs(&a).iter().map(|r| r.text.as_str()).collect::<Vec<_>>(),
        ["Measured"]
    );
}

// -------------------------------------------------------------------------------------------
// A page tree that is not a tree is refused, not counted
// -------------------------------------------------------------------------------------------

/// **A `/Kids` array that names a page twice, names its own node, or names a kid of no type is
/// refused.** `lopdf`'s `get_pages` keeps no visited set and skips a kid it cannot place, so the
/// first two read as two pages of one, and the third as none — each a page count an artifact
/// stated as `complete`.
#[test]
fn a_page_tree_that_is_not_a_tree_is_refused() {
    for (kids, page_type, refusal, lopdf_pages) in [
        (
            "[3 0 R 3 0 R]",
            "/Type /Page",
            "object 3 0 R is reached twice",
            2,
        ),
        (
            "[3 0 R 2 0 R]",
            "/Type /Page",
            "object 2 0 R is reached twice",
            2,
        ),
        ("[3 0 R]", "", "kid 3 0 R names no /Type", 0),
    ] {
        let bytes = pdf_from_objects(&[
            b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
            format!("<< /Type /Pages /Kids {kids} /Count 1 >>").into_bytes(),
            format!("<< {page_type} /Parent 2 0 R /MediaBox [0 0 300 144] >>").into_bytes(),
        ]);
        let lenient = lopdf::Document::load_mem(&bytes).expect("lopdf loads it");
        assert_eq!(
            lenient.get_pages().len(),
            lopdf_pages,
            "the control, for {kids}"
        );

        let e = Document::open_bytes(&bytes, &Profile::default()).expect_err(refusal);
        assert_eq!(e.code(), "malformed", "{e}");
        assert!(e.to_string().contains(refusal), "{e}");
    }
}

/// **A `/Pages` tree reads as deep as `get_pages` reads it** (review 2026-09-26). The walk
/// bounded levels where `get_pages` bounds pending sibling lists, so a legal 300-level chain, which
/// v0.61.0, Ghostscript and qpdf each read as one page, was refused. The bound now sits where
/// `get_pages` skips a node without a word, and nowhere else.
#[test]
fn a_page_tree_reads_as_deep_as_get_pages_reads_it() {
    // `levels` nested /Pages nodes and a page at the bottom. Each of the first `siblings` nodes
    // also holds a page after the node below it, pending while the walk descends.
    let tree = |levels: usize, siblings: usize| {
        let mut objects = vec![b"<< /Type /Catalog /Pages 2 0 R >>".to_vec()];
        for n in 2..levels + 2 {
            let sibling = if n - 1 <= siblings {
                format!(" {} 0 R", levels + 1 + n)
            } else {
                String::new()
            };
            objects.push(format!("<< /Type /Pages /Kids [{} 0 R{sibling}] >>", n + 1).into());
        }
        for parent in std::iter::once(levels + 1).chain(2..siblings + 2) {
            let page = format!("<< /Type /Page /Parent {parent} 0 R /MediaBox [0 0 300 144] >>");
            objects.push(page.into());
        }
        pdf_from_objects(&objects)
    };
    for (levels, siblings, reads) in [(300, 0, true), (257, 256, true), (258, 256, false)] {
        let bytes = tree(levels, siblings);
        let pages = siblings + 1;
        let lenient = lopdf::Document::load_mem(&bytes).expect("lopdf loads it");
        assert_eq!(
            lenient.get_pages().len() == pages,
            reads,
            "the control, {levels}"
        );

        match Document::open_bytes(&bytes, &Profile::default()) {
            Ok(doc) if reads => assert_eq!(doc.page_count() as usize, pages),
            Err(e) if !reads => assert!(e.to_string().contains("nests past 256 levels"), "{e}"),
            other => panic!("{levels} levels, {siblings} pending: {other:?}"),
        }
    }
}

// -------------------------------------------------------------------------------------------
// A document the empty user password opened says so (decision #31)
// -------------------------------------------------------------------------------------------

/// `measured-ink-box` encrypted RC4-40 (`/V 1 /R 2`) with an owner password and the given user
/// password. With an empty user password `lopdf` authenticates, decrypts and strips `/Encrypt`
/// at load, which is the shape the declaration is for; with a secret it stays locked.
fn encrypted_fixture(user_password: &str) -> Vec<u8> {
    let original = std::fs::read(engine_fx("measured-ink-box")).expect("fixture readable");
    let mut doc = lopdf::Document::load_mem(&original).expect("lopdf loads");
    // The security handler's key derivation reads the first `/ID` string (PDF 32000-1 §7.6.3.3,
    // Algorithm 2), and this fixture's trailer carries none. A fixed one keeps these bytes the
    // same on every run.
    let id = lopdf::Object::String(
        b"0123456789abcdef".to_vec(),
        lopdf::StringFormat::Hexadecimal,
    );
    doc.trailer.set("ID", vec![id.clone(), id]);
    let state = lopdf::EncryptionState::try_from(lopdf::EncryptionVersion::V1 {
        document: &doc,
        owner_password: "owner",
        user_password,
        permissions: lopdf::Permissions::default(),
    })
    .expect("an RC4-40 encryption state");
    doc.encrypt(&state)
        .expect("encrypts every string and stream");
    let mut out = Vec::new();
    doc.save_to(&mut out).expect("saves");
    out
}

fn codes(a: &ExtractArtifact) -> Vec<String> {
    a.assurance
        .limitations
        .iter()
        .map(|l| l.code.clone())
        .collect()
}

/// **An artifact from a document the empty user password opened declares it.** `lopdf`
/// authenticates the empty password, decrypts every object and removes `/Encrypt` before the
/// engine's encryption check runs, so such a document read exactly as a plaintext one and nothing
/// on the artifact said its bytes were ciphertext (`docs/25-KNOBS-SCOPE.md` §3.2, proposal 1).
/// Nothing is withheld, so it is a statement about the source rather than a gap.
#[test]
fn a_document_the_empty_user_password_opened_declares_it() {
    let bytes = encrypted_fixture("");
    let loaded = lopdf::Document::load_mem(&bytes).expect("lopdf loads it");
    assert!(
        loaded.was_encrypted() && !loaded.is_encrypted(),
        "the control: these bytes are ciphertext, and lopdf has already decrypted them"
    );

    let profile = Profile::default();
    let doc = Document::open_bytes(&bytes, &profile).expect("the empty password opened it");
    let a = ethos_parser_pdf::extract(&doc, &profile).expect("and it reads");
    assert!(
        codes(&a)
            .contains(&ethos_parser_pdf::limitations::ENCRYPTED_EMPTY_USER_PASSWORD.to_string()),
        "{:?}",
        codes(&a)
    );
    assert_eq!(
        runs(&a).iter().map(|r| r.text.as_str()).collect::<Vec<_>>(),
        ["Measured"],
        "and it reads what the plaintext fixture reads — nothing was withheld"
    );

    let c = ethos_parser_pdf::classify(&doc, &profile).expect("classify answers");
    assert!(
        c.assurance
            .limitations
            .iter()
            .any(|l| l.code == ethos_parser_pdf::limitations::ENCRYPTED_EMPTY_USER_PASSWORD),
        "classify declares it too, as it declares a repaired open"
    );

    // The two controls: a document with a user password is still refused, and a plaintext
    // document declares nothing.
    let locked = Document::open_bytes(&encrypted_fixture("secret"), &profile)
        .expect_err("a user password is still a refusal");
    assert_eq!(locked.code(), "encrypted", "{locked}");
    let plain = extract_ok(engine_fx("measured-ink-box"));
    assert!(
        !codes(&plain)
            .contains(&ethos_parser_pdf::limitations::ENCRYPTED_EMPTY_USER_PASSWORD.to_string()),
        "{:?}",
        codes(&plain)
    );
}

/// **An encrypted open whose object streams nest is refused.** `lopdf` 0.44.0's encrypted loader
/// fills object streams in `HashMap` order, so where one object stream is stored in another —
/// which PDF 32000-1 §7.5.7 forbids — which object a number resolves to depended on the run: a
/// 1,157-byte file built that way gave two different artifacts over twenty. The cross-reference
/// stream appended here lists object `n + 1` in object stream `n + 2`, and `n + 2` in a third. The
/// fixture's own objects are untouched, so only the refusal stands between it and an artifact.
#[test]
fn an_encrypted_open_whose_object_streams_nest_is_refused() {
    let mut bytes = encrypted_fixture("");
    let loaded = lopdf::Document::load_mem(&bytes).expect("lopdf loads it");
    let root = loaded
        .trailer
        .get(b"Root")
        .and_then(lopdf::Object::as_reference)
        .expect("a /Root");
    let encrypt = loaded
        .encryption_state
        .as_ref()
        .and_then(lopdf::EncryptionState::encrypt_object_id)
        .expect("an /Encrypt dictionary");
    let n = loaded.max_id + 1;
    // Two `/W [1 4 1]` rows of type 2, each naming its container.
    let rows: Vec<u8> = [n + 2, n + 3]
        .iter()
        .flat_map(|container| [&[2][..], &container.to_be_bytes(), &[0]].concat())
        .collect();
    let at = bytes.len();
    // The `/ID` is the one `encrypted_fixture` fixes, which the key derivation reads.
    let dict = format!(
        "<< /Type /XRef /Size {} /Index [{} 2] /W [1 4 1] /Root {} {} R /Encrypt {} {} R \
         /ID [(0123456789abcdef) (0123456789abcdef)] /Prev {} /Length {} >>",
        n + 3,
        n + 1,
        root.0,
        root.1,
        encrypt.0,
        encrypt.1,
        loaded.xref_start,
        rows.len()
    );
    bytes.extend_from_slice(format!("{n} 0 obj\n{dict}\nstream\n").as_bytes());
    bytes.extend_from_slice(&rows);
    bytes.extend_from_slice(format!("\nendstream\nendobj\nstartxref\n{at}\n%%EOF\n").as_bytes());

    let e = Document::open_bytes(&bytes, &Profile::default())
        .expect_err("refused, not read in hash order");
    assert_eq!(e.code(), "malformed", "{e}");
    assert!(
        e.to_string().contains(&format!(
            "object {} is stored in object stream {}",
            n + 1,
            n + 2
        )),
        "{e}"
    );
}

/// `annotation-contents` after `prepare`, encrypted AES-128 (`/V 4 /R 4`, crypt filter `/AESV2`)
/// under the empty user password and `encrypted_fixture`'s fixed `/ID`, and not yet saved, so a
/// test can change its ciphertext first. Each run draws its own initialisation vectors; nothing
/// read from these bytes depends on them.
fn aes_encrypted_annotations(prepare: impl FnOnce(&mut lopdf::Document)) -> lopdf::Document {
    use lopdf::encryption::crypt_filters::{Aes128CryptFilter, CryptFilter};
    let original = std::fs::read(engine_fx("annotation-contents")).expect("fixture readable");
    let mut doc = lopdf::Document::load_mem(&original).expect("lopdf loads");
    let id = lopdf::Object::String(
        b"0123456789abcdef".to_vec(),
        lopdf::StringFormat::Hexadecimal,
    );
    doc.trailer.set("ID", vec![id.clone(), id]);
    prepare(&mut doc);
    let aes: std::sync::Arc<dyn CryptFilter> = std::sync::Arc::new(Aes128CryptFilter);
    let state = lopdf::EncryptionState::try_from(lopdf::EncryptionVersion::V4 {
        document: &doc,
        encrypt_metadata: true,
        crypt_filters: std::collections::BTreeMap::from([(b"StdCF".to_vec(), aes)]),
        stream_filter: b"StdCF".to_vec(),
        string_filter: b"StdCF".to_vec(),
        owner_password: "owner",
        user_password: "",
        permissions: lopdf::Permissions::default(),
    })
    .expect("an AES-128 encryption state");
    doc.encrypt(&state)
        .expect("encrypts every string and stream");
    doc
}

fn saved(mut doc: lopdf::Document) -> Vec<u8> {
    let mut out = Vec::new();
    doc.save_to(&mut out).expect("saves");
    out
}

/// `annotation-contents`'s first annotation, `6 0 R`, the one whose `/Contents` is a string.
fn annotation_6(doc: &mut lopdf::Document) -> &mut lopdf::Dictionary {
    doc.get_object_mut((6, 0))
        .and_then(lopdf::Object::as_dict_mut)
        .expect("annotation 6 0 R")
}

/// **An encrypted open where an object does not decrypt is refused** (review 2026-09-26).
/// `lopdf` 0.44.0 discards a decryption error at load and keeps the object as the file writes it,
/// so with one annotation's `/Contents` a byte short of whole 16-byte blocks, that annotation read
/// its ciphertext as its text, `extracted`, exit 0.
#[test]
fn an_encrypted_open_where_an_object_does_not_decrypt_is_refused() {
    let profile = Profile::default();

    // The control: whole, it opens, declares the encrypted open, and reads the plaintext.
    let doc = Document::open_bytes(&saved(aes_encrypted_annotations(|_| {})), &profile)
        .expect("the empty password opened it");
    let a = ethos_parser_pdf::extract(&doc, &profile).expect("and it reads");
    assert!(
        object_texts(&a).contains(&"Check this figure against the appendix".to_string()),
        "{:?}",
        object_texts(&a)
    );
    assert!(
        codes(&a)
            .contains(&ethos_parser_pdf::limitations::ENCRYPTED_EMPTY_USER_PASSWORD.to_string()),
        "{:?}",
        codes(&a)
    );

    let mut broken = aes_encrypted_annotations(|_| {});
    let Ok(lopdf::Object::String(contents, _)) = annotation_6(&mut broken).get_mut(b"Contents")
    else {
        panic!("annotation 6 0 R carries its /Contents as a string");
    };
    contents.pop();
    let e = Document::open_bytes(&saved(broken), &profile)
        .expect_err("refused, not read as its ciphertext");
    assert_eq!(e.code(), "malformed", "{e}");
    assert!(
        e.to_string()
            .contains("object 6 0 R did not decrypt: invalid ciphertext length"),
        "{e}"
    );
}

/// **A signature's `/Contents` is read as written, and what follows it decrypted** (review
/// 2026-09-26). A signer stores it unencrypted, and `lopdf` decrypts it anyway: the error it
/// discards left the rest of the signature, and of any dictionary holding it, as ciphertext.
/// Three real forms signed for usage rights, encrypted AES, failed so. A
/// signature is a dictionary of `/Type /Sig` carrying `/ByteRange`, as qpdf reads one: with either
/// alone, a `/Contents` as written is refused like any other that does not decrypt.
#[test]
fn a_signatures_contents_is_read_as_written_and_what_follows_it_decrypted() {
    let signed = |signature: lopdf::Dictionary| {
        let mut doc = aes_encrypted_annotations(|doc| {
            // After `/T` and before `/Contents`: `lopdf` decrypts the one, fails on the
            // signature, and leaves the other as ciphertext.
            let mut annotation = lopdf::Dictionary::new();
            for (key, value) in annotation_6(doc).iter() {
                annotation.set(key.clone(), value.clone());
                if key == b"T" {
                    annotation.set("Sig", signature.clone());
                }
            }
            *annotation_6(doc) = annotation;
        });
        // As qpdf writes it: not encrypted, and five bytes, which is not whole AES blocks.
        let Ok(signature) = annotation_6(&mut doc)
            .get_mut(b"Sig")
            .and_then(lopdf::Object::as_dict_mut)
        else {
            panic!("the annotation holds the signature");
        };
        signature.set(
            "Contents",
            lopdf::Object::String(b"0\x80\x06\x09*".to_vec(), lopdf::StringFormat::Hexadecimal),
        );
        Document::open_bytes(&saved(doc), &Profile::default())
    };
    let contents = || lopdf::Object::String(Vec::new(), lopdf::StringFormat::Hexadecimal);
    let byte_range = || lopdf::Object::from(vec![0.into(), 0.into(), 0.into(), 0.into()]);

    let doc = signed(lopdf::dictionary! {
        "Type" => "Sig", "ByteRange" => byte_range(), "Contents" => contents()
    })
    .expect("a signature's /Contents is not decrypted");
    let a = ethos_parser_pdf::extract(&doc, &Profile::default()).expect("and it reads");
    assert!(
        object_texts(&a).contains(&"Check this figure against the appendix".to_string()),
        "the annotation's own strings, after the signature, are decrypted: {:?}",
        object_texts(&a)
    );

    for (what, signature) in [
        (
            "/ByteRange alone",
            lopdf::dictionary! { "ByteRange" => byte_range(), "Contents" => contents() },
        ),
        (
            "/Type /Sig alone",
            lopdf::dictionary! { "Type" => "Sig", "Contents" => contents() },
        ),
    ] {
        let e = signed(signature).expect_err(what);
        assert!(
            e.to_string()
                .contains("object 6 0 R did not decrypt: invalid ciphertext length"),
            "{what}: {e}"
        );
    }
}

// -------------------------------------------------------------------------------------------
// A dropped run still advances the pen (doc 22 amendments, OPEN-WORK §6)
// -------------------------------------------------------------------------------------------

/// `broken-font-encoding` with one text object showing `first` then `Kept`, and its
/// `/Differences` remapping code 65 — `A`, inside `/Widths`, so its width is declared while its
/// glyph name resolves to no character. The fixture's own codes 200 to 202 are outside
/// `/FirstChar`..`/LastChar`, so no width is declared for them and the pen could not travel over
/// them even in principle; this is the case where it can.
fn undecodable_then_kept(first: &[u8]) -> Vec<u8> {
    let original = std::fs::read(engine_fx("broken-font-encoding")).expect("fixture readable");
    let mut doc = lopdf::Document::load_mem(&original).expect("lopdf loads");
    let font = doc
        .objects
        .iter()
        .find(|(_, o)| matches!(o, lopdf::Object::Dictionary(d) if d.has(b"BaseFont")))
        .map(|(id, _)| *id)
        .expect("the fixture has a font");
    let encoding = lopdf::Dictionary::from_iter([
        ("Type", lopdf::Object::Name(b"Encoding".to_vec())),
        (
            "BaseEncoding",
            lopdf::Object::Name(b"WinAnsiEncoding".to_vec()),
        ),
        (
            "Differences",
            lopdf::Object::Array(vec![
                lopdf::Object::Integer(65),
                lopdf::Object::Name(b"nonexistentglyphone".to_vec()),
            ]),
        ),
    ]);
    doc.get_dictionary_mut(font)
        .expect("the font dictionary")
        .set("Encoding", encoding);

    let mut content = b"BT /F1 24 Tf 72 100 Td (".to_vec();
    content.extend_from_slice(first);
    content.extend_from_slice(b") Tj (Kept) Tj ET\n");
    let page = doc.get_pages()[&1];
    let stream = doc.add_object(lopdf::Stream::new(lopdf::Dictionary::new(), content));
    doc.get_dictionary_mut(page)
        .expect("the page")
        .set("Contents", lopdf::Object::Reference(stream));
    let mut out = Vec::new();
    doc.save_to(&mut out).expect("saves");
    out
}

/// **A run dropped at an undecodable code still advances the pen**, so a later run in the same
/// text object sits where the document draws it.
///
/// The pen used to stop at the refused code, and every run after it in that text object was
/// reported its width to the left. Measured against an independent reader: Ghostscript 10.06
/// renders `Kept` in the two documents below at exactly the same place — ink from 85.92pt in
/// both, at 300 dpi — because a glyph name that resolves to no character is still a glyph whose
/// width the font declares. The engine put it at 72pt, left of any ink on the page.
#[test]
fn a_dropped_run_still_advances_the_pen() {
    let kept_box = |bytes: &[u8]| -> (String, Vec<i64>) {
        let a = extracted(bytes).expect("reads");
        let run = runs(&a)
            .into_iter()
            .find(|r| r.text == "Kept")
            .expect("the second string is kept");
        let box_of = match &run.geometry {
            GeometryPresence::Measured(r) => vec![r.x0(), r.y0(), r.x1(), r.y1()],
            GeometryPresence::Absent(reason) => panic!("`Kept` must be measured: {reason:?}"),
        };
        (
            a.assurance
                .limitations
                .iter()
                .filter(|l| {
                    l.code == ethos_parser_pdf::limitations::BROKEN_FONT_ENCODING
                        && l.scope == ethos_parser_core::LimitationScope::Document
                })
                .count()
                .to_string(),
            box_of,
        )
    };

    // `B` decodes through WinAnsi; `A` is the remapped code and is dropped.
    let (declared_control, control) = kept_box(&undecodable_then_kept(b"B"));
    let (declared_dropped, dropped) = kept_box(&undecodable_then_kept(b"A"));

    assert_eq!(declared_control, "0", "the control drops nothing");
    assert_eq!(
        declared_dropped, "1",
        "and the other declares its dropped run"
    );
    assert_eq!(
        dropped, control,
        "`Kept` must sit where the document draws it, dropped run or not"
    );
    // The pen travelled one 24pt glyph at 500/1000 em: 12 points, 1 200 centipoints.
    assert_eq!(dropped[0], 8400, "72pt + 12pt, in centipoints: {dropped:?}");
}

// -------------------------------------------------------------------------------------------
// An empty `/ToUnicode` destination, and what `scalar_code_mismatch` can and cannot say
// -------------------------------------------------------------------------------------------

/// `measured-ink-box` with a `/ToUnicode` mapping code 65 to nothing and code 66 to `fi`, and
/// one text object showing both.
fn empty_destination_and_ligature() -> Vec<u8> {
    let cmap = b"/CIDInit /ProcSet findresource begin\n\
        12 dict begin\n\
        begincmap\n\
        /CMapName /EthosEmptyDestination def\n\
        /CMapType 2 def\n\
        1 begincodespacerange\n\
        <41> <42>\n\
        endcodespacerange\n\
        2 beginbfchar\n\
        <41> <>\n\
        <42> <00660069>\n\
        endbfchar\n\
        endcmap\n\
        CMapName currentdict /CMap defineresource pop\n\
        end\n\
        end";
    let original = std::fs::read(engine_fx("measured-ink-box")).expect("fixture readable");
    let mut doc = lopdf::Document::load_mem(&original).expect("lopdf loads");
    let font = doc
        .objects
        .iter()
        .find(|(_, o)| matches!(o, lopdf::Object::Dictionary(d) if d.has(b"BaseFont")))
        .map(|(id, _)| *id)
        .expect("the fixture has a font");
    let stream = doc.add_object(lopdf::Stream::new(lopdf::Dictionary::new(), cmap.to_vec()));
    doc.get_dictionary_mut(font)
        .expect("the font dictionary")
        .set("ToUnicode", lopdf::Object::Reference(stream));

    let page = doc.get_pages()[&1];
    let content = doc.add_object(lopdf::Stream::new(
        lopdf::Dictionary::new(),
        b"BT /F1 24 Tf 72 100 Td (AB) Tj ET\n".to_vec(),
    ));
    doc.get_dictionary_mut(page)
        .expect("the page")
        .set("Contents", lopdf::Object::Reference(content));
    let mut out = Vec::new();
    doc.save_to(&mut out).expect("saves");
    out
}

/// **An empty destination offsets a ligature, and `scalar_code_mismatch` reads false.**
///
/// The flag is a comparison of two counts, by its own definition in the contract, not a mapping
/// from codes to characters: here two codes produce two characters — one of them none, the other
/// two — and the counts agree while the run is not 1:1. Decided by measurement on 2026-09-18
/// rather than refused or re-defined: across 311 PDFs, 40,339 `bfchar` entries and 2,806
/// `bfrange` rows, **no destination is empty**, while 698 destinations in 95 documents carry
/// several scalars. Refusing an empty destination would drop a whole run for a code the document
/// chose to give no text. This test exists so the case is visible rather than discovered.
#[test]
fn the_empty_destination_offsets_a_ligature() {
    let a = extracted(&empty_destination_and_ligature()).expect("reads");
    let run = runs(&a);
    assert_eq!(run.len(), 1, "one string, one run");
    assert_eq!(
        run[0].text, "fi",
        "code 65 gives nothing, code 66 gives `fi`"
    );
    assert_eq!(
        run[0].char_codes,
        vec![65, 66],
        "and both codes are on the artifact, so a reader can see the run is not 1:1"
    );
    assert!(
        !run[0].scalar_code_mismatch,
        "two codes, two characters: the counts agree and the flag cannot see the offset"
    );
}

// -------------------------------------------------------------------------------------------
// Right-to-left text: what this engine does with it, measured
// -------------------------------------------------------------------------------------------

/// **Right-to-left text keeps the order the page draws it, and is read right to left beside it**
/// (decision #54).
///
/// `rtl-hebrew-visual-order` draws the four letters of `שלום` — ש ל ו ם in logical order, read
/// right to left — as `<0004000300020001>`, which is the order their glyphs sit on the page for a
/// producer whose layout engine has already resolved bidi. Every such producer writes it this way.
/// The run's `text` and `char_codes` are what the page draws, the logical word reversed, exactly
/// as before the rule: `Extracted`, and nothing overwrites them. Beside them, `right-to-left-lines-v1`
/// reads the line right to left — its glyphs taken where they sit and read from the right — and
/// the run's `reading` is the word as written, `Computed`.
///
/// So a quote copied out of a viewer still matches `text`, and a quote typed in logical order now
/// matches the reading, which is what the projections and `locate` search. The artifact declared
/// the drawn order as `right-to-left-not-reordered` from 2026-09-23; since the rule, that
/// declaration counts only runs it leaves unread, and here it reads every one.
#[test]
fn right_to_left_text_keeps_the_order_the_page_draws_and_is_read_beside_it() {
    let a = extract_ok(engine_fx("rtl-hebrew-visual-order"));
    let run = runs(&a);
    assert_eq!(run.len(), 1, "one string, one run");

    let logical = "\u{5E9}\u{5DC}\u{5D5}\u{5DD}";
    assert_eq!(
        run[0].text,
        logical.chars().rev().collect::<String>(),
        "the text is the logical word reversed, because that is the order the page draws it"
    );
    assert_eq!(
        run[0].char_codes,
        vec![4, 3, 2, 1],
        "and the codes say which glyphs those were, in the same order"
    );
    assert!(
        !run[0].scalar_code_mismatch,
        "four codes, four scalars: nothing about right-to-left text sets this flag"
    );
    let reading = run[0]
        .reading
        .as_ref()
        .expect("the line is read right to left");
    assert_eq!(
        reading.text, logical,
        "read from the right, the word as written"
    );
    assert!(
        reading.synthesized.is_empty(),
        "the reader inserted nothing"
    );

    // The four glyphs are 500 glyph units each at 12 pt: 6 pt, 2 400 centipoints in total, and
    // the box grows to the RIGHT from the origin, as it does for left-to-right text — the page's
    // own geometry, untouched by the reading.
    assert_eq!(run[0].locator.advance, Some(2400));
    match &run[0].geometry {
        GeometryPresence::Measured(r) => {
            assert_eq!(r.x0(), run[0].locator.origin_x);
            assert_eq!(r.x1() - r.x0(), 2400);
        }
        GeometryPresence::Absent(reason) => panic!("the fixture has metrics: {reason:?}"),
    }

    assert!(
        !a.assurance
            .limitations
            .iter()
            .any(|l| l.code == ethos_parser_core::codes::RIGHT_TO_LEFT_NOT_REORDERED),
        "every right-to-left run here is read, so nothing is left in the page's order alone"
    );
}

/// **A cell of right-to-left text reads as its runs do** (decision #54). `ruled-table-grid`'s
/// grid, each cell holding a Hebrew word drawn as its glyphs sit, left to right: the cell's text
/// is its runs' readings in reading order, the concatenation a cell's text has always been, of
/// the text each run is read as — and each run still holds the order the page drew.
#[test]
fn a_ruled_cell_of_right_to_left_text_reads_as_its_runs_do() {
    let stream = |data: &[u8]| {
        [
            format!("<< /Length {} >>\nstream\n", data.len()).as_bytes(),
            data,
            b"\nendstream",
        ]
        .concat()
    };
    let bytes = pdf_from_objects(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 200] /Resources << /Font << /F1 5 0 R \
           >> >> /Contents 4 0 R >>"
            .to_vec(),
        stream(
            b"1 w 40 120 100 40 re S 140 120 100 40 re S 240 120 100 40 re S \
              40 80 100 40 re S 140 80 100 40 re S 240 80 100 40 re S \
              40 40 100 40 re S 140 40 100 40 re S 240 40 100 40 re S \
              BT /F1 12 Tf 1 0 0 1 50 134 Tm (dcba) Tj 1 0 0 1 150 134 Tm (cb) Tj \
              1 0 0 1 250 134 Tm (ed) Tj 1 0 0 1 50 94 Tm (ba) Tj 1 0 0 1 150 94 Tm (dc) Tj \
              1 0 0 1 250 94 Tm (ae) Tj 1 0 0 1 50 54 Tm (cab) Tj 1 0 0 1 150 54 Tm (eb) Tj \
              1 0 0 1 250 54 Tm (da) Tj ET",
        ),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /FirstChar 97 /LastChar 101 \
           /Widths [500 500 500 500 500] /ToUnicode 6 0 R >>"
            .to_vec(),
        // `a` to `e` are alef to he.
        stream(
            b"begincmap 1 begincodespacerange <00> <FF> endcodespacerange 5 beginbfchar \
              <61> <05D0> <62> <05D1> <63> <05D2> <64> <05D3> <65> <05D4> endbfchar endcmap",
        ),
    ]);
    let a = extracted(&bytes).expect("reads");
    let page = &a.pages[0];
    let table = page.tables.first().expect("the grid is a table");
    for cell in &table.cells {
        let read: String = cell
            .run_indices
            .iter()
            .map(|&i| {
                page.runs[i]
                    .reading
                    .as_ref()
                    .expect("every line here is read")
            })
            .map(|r| r.text.as_str())
            .collect();
        assert_eq!(cell.text, read, "a cell's text is its runs' readings");
    }
    // `dcba` is drawn `דגבא` and read `אבגד`.
    let first = page
        .runs
        .iter()
        .find(|r| r.text == "\u{5D3}\u{5D2}\u{5D1}\u{5D0}")
        .expect("the run keeps the order the page drew");
    assert_eq!(
        first.reading.as_ref().map(|r| r.text.as_str()),
        Some("\u{5D0}\u{5D1}\u{5D2}\u{5D3}")
    );
    assert!(
        table
            .cells
            .iter()
            .any(|c| c.text == "\u{5D0}\u{5D1}\u{5D2}\u{5D3}"),
        "{:?}",
        table.cells.iter().map(|c| &c.text).collect::<Vec<_>>()
    );
}

/// **A char offset counts SCALARS — not UTF-8 bytes, not UTF-16 units — and nothing is normalised.**
///
/// `scalar-units-non-bmp` is the first document in either corpus that can tell those apart. Its one
/// run draws three CIDs: U+1D11E MUSICAL SYMBOL G CLEF, then `e`, then COMBINING ACUTE ACCENT. That
/// is **3 scalars, 4 UTF-16 units and 7 UTF-8 bytes** — three different numbers, which is the whole
/// reason the fixture exists. `scalar_code_mismatch` compares the scalar count against the code
/// count, so a reader counting units or bytes reports a mismatch on this run and a reader counting
/// scalars does not.
///
/// The combining sequence is the second half. `e` + U+0301 is canonically equivalent to the single
/// scalar U+00E9, so any reader applying NFC turns three scalars into two — which is what
/// `locate`'s no-normalisation rule forbids and what `26-LOCATE-SCOPE.md` §9 could hold only with
/// hand-built structs until this document existed.
#[test]
fn a_char_offset_counts_scalars_and_nothing_is_normalised() {
    let a = extract_ok(engine_fx("scalar-units-non-bmp"));
    let run = runs(&a);
    assert_eq!(run.len(), 1, "one string, one run");

    // Built from its scalars rather than written as a literal, so the three counts below are
    // read off the same characters this names.
    let expected: String = ['\u{1D11E}', 'e', '\u{301}'].iter().collect();
    assert_eq!(
        run[0].text, expected,
        "the three scalars the /ToUnicode map names"
    );

    // The three counts that differ, stated as the numbers they are.
    assert_eq!(run[0].text.chars().count(), 3, "scalars");
    assert_eq!(
        run[0].text.encode_utf16().count(),
        4,
        "UTF-16 units — the clef is a surrogate pair"
    );
    assert_eq!(run[0].text.len(), 7, "UTF-8 bytes");

    assert_eq!(
        run[0].char_codes,
        vec![1, 2, 3],
        "one code per scalar, in the page's order"
    );
    assert!(
        !run[0].scalar_code_mismatch,
        "three codes and three SCALARS agree. A reader counting UTF-16 units would see 4 against \
         3 here and set this flag, which is what makes this fixture discriminate"
    );

    // Not normalised: the combining sequence survives as two scalars, as the document wrote it.
    let composed = '\u{E9}';
    assert!(
        !run[0].text.contains(composed),
        "NFC would compose `e` + U+0301 into U+00E9 and turn three scalars into two: {:?}",
        run[0].text
    );
    assert_eq!(
        run[0].text.chars().nth(2),
        Some('\u{301}'),
        "the combining mark is still its own scalar"
    );
}

/// **A document that draws no right-to-left scalar declares nothing**, which is what makes the
/// declaration above worth reading. The negative control for the test above: without it, a code
/// that rode every artifact would pass that assertion just as well.
#[test]
fn a_document_without_right_to_left_text_declares_nothing_about_it() {
    let a = extract_ok(engine_fx("markdown-two-blocks"));
    assert!(
        !a.assurance
            .limitations
            .iter()
            .any(|l| l.code == ethos_parser_core::codes::RIGHT_TO_LEFT_NOT_REORDERED),
        "no right-to-left scalar is drawn here, so nothing is declared about one"
    );
}

/// **An astral right-to-left scalar is declared too** (review 2026-09-26). The block test read
/// three BMP ranges, so Adlam, Hanifi Rohingya, Imperial Aramaic or the Arabic mathematical
/// alphabet declared nothing, where the declaration's absence reads as *no right-to-left text*.
///
/// Since decision #54 the declaration counts the runs the right-to-left rule leaves unread, so the
/// Adlam letter is drawn here with three Latin ones: a line mostly left to right, which the rule
/// does not read.
#[test]
fn an_astral_right_to_left_scalar_is_declared() {
    let stream = |data: &[u8]| {
        [
            format!("<< /Length {} >>\nstream\n", data.len()).as_bytes(),
            data,
            b"\nendstream",
        ]
        .concat()
    };
    let bytes = pdf_from_objects(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 144] /Resources << /Font << /F1 5 0 R \
           >> >> /Contents 4 0 R >>"
            .to_vec(),
        stream(b"BT /F1 24 Tf 72 72 Td (ABCD) Tj ET"),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /ToUnicode 6 0 R >>".to_vec(),
        // U+1E900, ADLAM CAPITAL LETTER ALIF, as its UTF-16 surrogate pair, then `bcd`.
        stream(
            b"begincmap 1 begincodespacerange <00> <FF> endcodespacerange 4 beginbfchar \
              <41> <D83ADD00> <42> <0062> <43> <0063> <44> <0064> endbfchar endcmap",
        ),
    ]);
    let a = extracted(&bytes).expect("reads");
    assert_eq!(runs(&a)[0].text, "\u{1E900}bcd");
    assert_eq!(
        runs(&a)[0].reading,
        None,
        "a line mostly left to right is not read"
    );
    assert!(
        a.assurance
            .limitations
            .iter()
            .any(|l| l.code == ethos_parser_core::codes::RIGHT_TO_LEFT_NOT_REORDERED),
        "an Adlam run is right-to-left text drawn in page order, like a Hebrew one"
    );
}

/// **A `U+FFFD` the document's own `/ToUnicode` maps a code to is read and counted** (review
/// 2026-09-26). It entered the evidence with nothing declared, where nothing downstream can
/// tell it from a substitution — which this engine never makes.
#[test]
fn a_replacement_character_a_font_maps_a_code_to_is_read_and_counted() {
    let stream = |data: &[u8]| {
        [
            format!("<< /Length {} >>\nstream\n", data.len()).as_bytes(),
            data,
            b"\nendstream",
        ]
        .concat()
    };
    let document = |destination: &str| {
        pdf_from_objects(&[
            b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 144] /Resources << /Font << /F1 5 0 R \
               >> >> /Contents 4 0 R >>"
                .to_vec(),
            stream(b"BT /F1 24 Tf 72 72 Td (AB) Tj ET"),
            b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /ToUnicode 6 0 R >>".to_vec(),
            stream(
                format!(
                    "begincmap 1 begincodespacerange <00> <FF> endcodespacerange 2 beginbfchar \
                     <41> <0041> <42> <{destination}> endbfchar endcmap"
                )
                .as_bytes(),
            ),
        ])
    };
    let declared = |a: &ExtractArtifact| {
        a.assurance
            .limitations
            .iter()
            .filter(|l| l.code == ethos_parser_core::codes::REPLACEMENT_CHARACTER_IN_TEXT)
            .cloned()
            .collect::<Vec<_>>()
    };

    let a = extracted(&document("FFFD")).expect("reads");
    assert_eq!(
        runs(&a)[0].text,
        "A\u{FFFD}",
        "read as the document writes it"
    );
    let limitation = declared(&a);
    assert_eq!(limitation.len(), 1, "declared once: {limitation:?}");
    assert_eq!(
        limitation[0].scope,
        ethos_parser_core::LimitationScope::Document
    );
    assert!(
        limitation[0].detail.starts_with("1 text run(s)"),
        "{}",
        limitation[0].detail
    );

    let b = extracted(&document("0042")).expect("reads");
    assert_eq!(runs(&b)[0].text, "AB");
    assert!(declared(&b).is_empty(), "no U+FFFD, nothing declared");
}

/// **A control or private-use character a font maps a code to is read as written and counted**
/// (decision #192). Each is the document's own statement, a font's character map that may be
/// wrong, and nothing downstream can otherwise see it. Counted per run, as `U+FFFD` is; white space
/// is not a control character here.
#[test]
fn control_and_private_use_characters_a_font_maps_codes_to_are_read_and_counted() {
    let stream = |data: &[u8]| {
        [
            format!("<< /Length {} >>\nstream\n", data.len()).as_bytes(),
            data,
            b"\nendstream",
        ]
        .concat()
    };
    let document = |destination: &str| {
        pdf_from_objects(&[
            b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 144] /Resources << /Font << /F1 5 0 R \
               >> >> /Contents 4 0 R >>"
                .to_vec(),
            stream(b"BT /F1 24 Tf 72 72 Td (AB) Tj 0 -30 Td (BA) Tj ET"),
            b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /ToUnicode 6 0 R >>".to_vec(),
            stream(
                format!(
                    "begincmap 1 begincodespacerange <00> <FF> endcodespacerange 2 beginbfchar \
                     <41> <0041> <42> <{destination}> endbfchar endcmap"
                )
                .as_bytes(),
            ),
        ])
    };
    let counted = |a: &ExtractArtifact| {
        [
            ethos_parser_core::codes::CONTROL_CHARACTER_IN_TEXT,
            ethos_parser_core::codes::PRIVATE_USE_CHARACTER_IN_TEXT,
        ]
        .map(|code| {
            let found: Vec<_> = a
                .assurance
                .limitations
                .iter()
                .filter(|l| l.code == code)
                .collect();
            assert!(found.len() <= 1, "declared once: {found:?}");
            found.first().map(|l| {
                assert_eq!(l.scope, ethos_parser_core::LimitationScope::Document);
                l.detail.split(' ').next().unwrap_or_default().to_string()
            })
        })
    };
    let texts = |a: &ExtractArtifact| runs(a).iter().map(|r| r.text.clone()).collect::<Vec<_>>();

    let control = extracted(&document("0001")).expect("reads");
    assert_eq!(texts(&control), ["A\u{1}", "\u{1}A"], "read as written");
    assert_eq!(counted(&control), [Some("2".into()), None]);

    let private = extracted(&document("E000")).expect("reads");
    assert_eq!(
        texts(&private),
        ["A\u{E000}", "\u{E000}A"],
        "read as written"
    );
    assert_eq!(counted(&private), [None, Some("2".into())]);

    // Plane 15, as a `/ToUnicode` CMap writes it: a UTF-16BE surrogate pair.
    let astral = extracted(&document("DB80DC00")).expect("reads");
    assert_eq!(texts(&astral), ["A\u{F0000}", "\u{F0000}A"]);
    assert_eq!(counted(&astral), [None, Some("2".into())]);

    // White space is not counted, `U+0085` included, though it is a control character too.
    for spacing in ["0009", "000A", "0085"] {
        let a = extracted(&document(spacing)).expect("reads");
        assert_eq!(counted(&a), [None, None], "{spacing}: {:?}", texts(&a));
    }
    let plain = extracted(&document("0042")).expect("reads");
    assert_eq!(texts(&plain), ["AB", "BA"]);
    assert_eq!(
        counted(&plain),
        [None, None],
        "nothing to count, nothing declared"
    );
}

/// **A tagged document whose tree tags no heading has its headings read from type; one whose
/// tree tags a heading has none read** (decision #94). One page — a display line at twice the body
/// type above five body lines — under a tree that binds the display line as `/P`, then as `/H1`:
/// under `/P` the line is an inferred heading and the artifact says why the rule ran, the tree
/// tagging no heading; under `/H1` the author's heading stands and nothing is inferred.
#[test]
fn a_tree_that_tags_no_heading_leaves_headings_to_the_rule() {
    let stream = |data: &[u8]| {
        [
            format!("<< /Length {} >>\nstream\n", data.len()).as_bytes(),
            data,
            b"\nendstream",
        ]
        .concat()
    };
    let document = |role: &str, role_map: &str| {
        let mut content =
            String::from("/P << /MCID 0 >> BDC BT /F1 24 Tf 72 700 Td (Display line) Tj ET EMC\n");
        for i in 0..5 {
            content.push_str(&format!(
                "/P << /MCID {} >> BDC BT /F1 12 Tf 72 {} Td (A line of body text, number {i}) Tj ET EMC\n",
                i + 1,
                650 - 20 * i
            ));
        }
        pdf_from_objects(&[
            b"<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 6 0 R >>".to_vec(),
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 5 0 R \
               >> >> /Contents 4 0 R >>"
                .to_vec(),
            stream(content.as_bytes()),
            b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
            format!("<< /Type /StructTreeRoot /K [7 0 R 8 0 R] {role_map} >>").into_bytes(),
            format!("<< /Type /StructElem /S /{role} /P 6 0 R /Pg 3 0 R /K 0 >>").into_bytes(),
            b"<< /Type /StructElem /S /P /P 6 0 R /Pg 3 0 R /K [1 2 3 4 5] >>".to_vec(),
        ])
    };
    let inferred = |a: &ExtractArtifact| {
        runs(a)
            .iter()
            .filter(|r| r.inferred_heading)
            .map(|r| r.text.clone())
            .collect::<Vec<_>>()
    };
    let declared = |a: &ExtractArtifact| {
        a.assurance
            .limitations
            .iter()
            .find(|l| l.code == ethos_parser_core::codes::HEADINGS_INFERRED_FROM_TYPE)
            .map(|l| l.detail.clone())
    };
    let paragraph = extracted(&document("P", "")).expect("reads");
    assert_eq!(inferred(&paragraph), ["Display line"]);
    let detail = declared(&paragraph).expect("the inference is declared");
    assert!(
        detail.contains("structure tree tags no heading"),
        "{detail}"
    );
    assert!(detail.contains("NONE is the author's"), "{detail}");

    for role in ["H", "H1", "H2", "H3", "H4", "H5", "H6"] {
        let heading = extracted(&document(role, "")).expect("reads");
        assert!(inferred(&heading).is_empty(), "the author tagged an {role}");
        assert_eq!(declared(&heading), None);
    }
    let mapped = extracted(&document("Heading1", "/RoleMap << /Heading1 /H1 >>")).expect("reads");
    assert!(
        inferred(&mapped).is_empty(),
        "a role the tree maps to /H1 is a heading"
    );
}

/// **`/ActualText`, `/Alt` and `/E` are declared unread** (review 2026-09-26). The page's
/// `/Span << /ActualText (Example) >>` reads `Ex-`, the glyphs drawn, where a viewer copies
/// `Example`; and a structure element's `/Alt` is in no node. Neither was declared.
#[test]
fn actual_text_alt_and_e_are_declared_unread() {
    let stream = |data: &[u8]| {
        [
            format!("<< /Length {} >>\nstream\n", data.len()).as_bytes(),
            data,
            b"\nendstream",
        ]
        .concat()
    };
    let document = |props: &str, tree: bool| {
        let root = if tree { "/StructTreeRoot 6 0 R" } else { "" };
        pdf_from_objects(&[
            format!("<< /Type /Catalog /Pages 2 0 R {root} >>").into_bytes(),
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 144] /Resources << /Font << /F1 5 0 R \
               >> >> /Contents 4 0 R >>"
                .to_vec(),
            stream(format!("/Span {props} BDC BT /F1 12 Tf 72 72 Td (Ex-) Tj ET EMC").as_bytes()),
            b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
            b"<< /Type /StructTreeRoot /K 7 0 R >>".to_vec(),
            b"<< /Type /StructElem /S /Figure /P 6 0 R /Pg 3 0 R /K 0 /Alt (A chart) >>".to_vec(),
        ])
    };
    let declared = |a: &ExtractArtifact| {
        a.assurance
            .limitations
            .iter()
            .find(|l| l.code == ethos_parser_core::codes::ACTUAL_TEXT_NOT_READ)
            .map(|l| (l.scope, l.detail.clone()))
    };

    let marked = extracted(&document("<< /MCID 0 /ActualText (Example) >>", false)).expect("reads");
    assert_eq!(
        runs(&marked)[0].text,
        "Ex-",
        "the glyphs drawn, not the replacement"
    );
    let (scope, detail) = declared(&marked).expect("declared");
    assert_eq!(scope, ethos_parser_core::LimitationScope::Document);
    assert!(
        detail.starts_with("1 marked-content sequence(s) and 0 structure element(s)"),
        "{detail}"
    );

    let element = extracted(&document("<< /MCID 0 >>", true)).expect("reads");
    let (_, detail) = declared(&element).expect("declared");
    assert!(
        detail.starts_with("0 marked-content sequence(s) and 1 structure element(s)"),
        "{detail}"
    );

    let neither = extracted(&document("<< /MCID 0 >>", false)).expect("reads");
    assert_eq!(
        declared(&neither),
        None,
        "nothing carried, nothing declared"
    );
}

/// **A font this profile cannot decode refuses where it is drawn with, not where a page lists
/// it**. A page listing a `/GBK-EUC-H` font and drawing nothing with it was refused
/// whole; one corpus document was, over a font none of its text uses.
#[test]
fn a_font_this_profile_cannot_decode_refuses_only_where_it_is_drawn_with() {
    let stream = |data: &[u8]| {
        [
            format!("<< /Length {} >>\nstream\n", data.len()).as_bytes(),
            data,
            b"\nendstream",
        ]
        .concat()
    };
    let document = |content: &[u8]| {
        pdf_from_objects(&[
            b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 144] /Resources << /Font << /F1 5 0 R \
               /F2 6 0 R >> >> /Contents 4 0 R >>"
                .to_vec(),
            stream(content),
            b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
            b"<< /Type /Font /Subtype /Type0 /BaseFont /SimSun /Encoding /GBK-EUC-H >>".to_vec(),
        ])
    };

    let unused = extracted(&document(b"BT /F1 12 Tf 72 72 Td (Hello) Tj ET")).expect("reads");
    assert_eq!(runs(&unused)[0].text, "Hello");
    for code in [
        ethos_parser_core::codes::COMPOSITE_FONT_CODES_FROM_TOUNICODE,
        ethos_parser_pdf::limitations::FONT_WIDTHS_ABSENT,
    ] {
        assert!(
            !unused.assurance.limitations.iter().any(|l| l.code == code),
            "a font nothing is drawn with is described by nothing: {code}"
        );
    }

    let drawn = document(b"BT /F1 12 Tf 72 72 Td (Hello) Tj ET BT /F2 12 Tf 72 40 Td <3041> Tj ET");
    let e = extracted(&drawn).expect_err("drawn with, it refuses as before");
    assert_eq!(e.code(), "unsupported", "{e}");
    assert!(
        e.to_string().starts_with(
            "unsupported encoding: /Encoding /GBK-EUC-H is not a simple encoding this profile \
             carries"
        ),
        "{e}"
    );
}

/// **An `/Identity-H` font with no `/ToUnicode` costs its runs, not the document** (ParseBench,
/// 2026-10-03). The code is the CID, so the string splits and nothing about the page is unread
/// except those characters: the run is omitted and counted under `broken-font-encoding`, as a
/// simple font's is. Four of ParseBench's 506 text documents were refused whole over such a font;
/// one read 1,096 runs and dropped 9. A document where nothing decodes is still refused.
#[test]
fn an_identity_font_without_tounicode_drops_its_runs_and_keeps_the_page() {
    let stream = |data: &[u8]| {
        [
            format!("<< /Length {} >>\nstream\n", data.len()).as_bytes(),
            data,
            b"\nendstream",
        ]
        .concat()
    };
    let document = |content: &[u8]| {
        pdf_from_objects(&[
            b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 144] /Resources << /Font << /F1 5 0 R \
               /F2 6 0 R >> >> /Contents 4 0 R >>"
                .to_vec(),
            stream(content),
            b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
            b"<< /Type /Font /Subtype /Type0 /BaseFont /X /Encoding /Identity-H >>".to_vec(),
        ])
    };

    let mixed =
        document(b"BT /F1 12 Tf 72 72 Td (Hello) Tj ET BT /F2 12 Tf 72 40 Td <00030004> Tj ET");
    let a = extracted(&mixed).expect("the page is read");
    assert_eq!(
        runs(&a).iter().map(|r| r.text.as_str()).collect::<Vec<_>>(),
        ["Hello"]
    );
    let declared = a
        .assurance
        .limitations
        .iter()
        .find(|l| l.code == ethos_parser_pdf::limitations::BROKEN_FONT_ENCODING)
        .expect("the dropped run is declared");
    assert!(
        declared.detail.starts_with("1 text run(s)"),
        "{}",
        declared.detail
    );

    let alone = document(b"BT /F2 12 Tf 72 40 Td <00030004> Tj ET");
    let e = extracted(&alone).expect_err("nothing decodes, so no artifact");
    assert_eq!(e.code(), "unsupported", "{e}");
}

// -------------------------------------------------------------------------------------------
// Outline titles
// -------------------------------------------------------------------------------------------

/// **An outline `/Title` held in an indirect object is read where it points** (review 2026-09-26).
/// PDF 32000-1 §7.3.10 lets any value be indirect, and the reader counted such a title as one
/// holding a byte it would not decode.
#[test]
fn an_indirect_outline_title_is_read() {
    let bytes = pdf_from_objects(&[
        b"<< /Type /Catalog /Pages 2 0 R /Outlines 4 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 144] >>".to_vec(),
        b"<< /Type /Outlines /First 5 0 R /Last 5 0 R /Count 1 >>".to_vec(),
        b"<< /Title 6 0 R /Parent 4 0 R /Dest [3 0 R /Fit] >>".to_vec(),
        b"(Chapter one)".to_vec(),
    ]);
    let a = extracted(&bytes).expect("reads");
    assert_eq!(
        a.outlines
            .iter()
            .map(|o| o.title.as_deref())
            .collect::<Vec<_>>(),
        [Some("Chapter one")]
    );
}

/// **An outline title is read through the derived PDFDocEncoding table, or is absent and counted**
/// (`docs/29-OUTLINES-SCOPE.md` §9 `S-ENC`). `0x85`, `0x84` and `0x90` are the three codes the 69
/// titles this repository's corpus could not title were written with; `0xA0` is the euro sign;
/// `0x9F` is a code qpdf, pdf.js and Ghostscript part over, so that entry keeps its place and
/// loses only its title.
#[test]
fn an_outline_title_is_read_through_pdfdoc_encoding_or_absent_and_counted() {
    let titles: [&[u8]; 5] = [
        b"Backup \x85 Cryptographic",
        b"TASKS\x84SYSTEM",
        b"ORDER 14028\x90s",
        b"Price \xa05",
        b"Bad \x9f code",
    ];
    let mut objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R /Outlines 4 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 144] >>".to_vec(),
        b"<< /Type /Outlines /First 5 0 R /Last 9 0 R /Count 5 >>".to_vec(),
    ];
    for (i, title) in titles.iter().enumerate() {
        let hex: String = title.iter().map(|b| format!("{b:02X}")).collect();
        let prev = if i > 0 {
            format!(" /Prev {} 0 R", 4 + i)
        } else {
            String::new()
        };
        let next = if i < 4 {
            format!(" /Next {} 0 R", 6 + i)
        } else {
            String::new()
        };
        objects.push(
            format!("<< /Title <{hex}> /Parent 4 0 R /Dest [3 0 R /Fit]{prev}{next} >>")
                .into_bytes(),
        );
    }
    let a = extracted(&pdf_from_objects(&objects)).expect("reads");
    assert_eq!(
        a.outlines
            .iter()
            .map(|o| o.title.as_deref())
            .collect::<Vec<_>>(),
        [
            Some("Backup \u{2013} Cryptographic"),
            Some("TASKS\u{2014}SYSTEM"),
            Some("ORDER 14028\u{2019}s"),
            Some("Price \u{20ac}5"),
            None,
        ]
    );
    let declared: Vec<_> = a
        .assurance
        .limitations
        .iter()
        .filter(|l| l.code == ethos_parser_core::codes::OUTLINE_TITLE_UNDECODABLE)
        .collect();
    assert_eq!(declared.len(), 1, "{declared:?}");
    assert!(
        declared[0].detail.starts_with("1 outline entry title(s)"),
        "{}",
        declared[0].detail
    );
}

/// **A run is placed in a ruled cell by its first inked character** (`ruled-rects-v13`, decision
/// #71), end to end. A two-by-two grid ruled on a letter page, its second row's figure `2008` and,
/// under a word spacing that widens the space before it, ` None`: the run's origin is where `2008`
/// ended, in the first column, and its ink in the second. Placed by its origin, both values read
/// as one cell; by its first glyph, each is its own. Under a narrower spacing that leaves `N` in
/// the first column and carries only the word's end across, it stays there. The run's locator is
/// the pen's either way.
#[test]
fn a_run_is_placed_in_a_ruled_cell_where_its_first_glyph_stands() {
    let grid = "0 g 100 600 400.5 0.5 re f 100 640 400.5 0.5 re f 100 680 400.5 0.5 re f \
                100 600 0.5 80.5 re f 300 600 0.5 80.5 re f 500 600 0.5 80.5 re f \
                BT /F1 10 Tf 110 660 Td (Year) Tj ET BT /F1 10 Tf 310 660 Td (Fee) Tj ET";
    let cells = |tw: u32| -> (Vec<String>, i64) {
        let a = helvetica_letter_page(&format!(
            "{grid} BT /F1 10 Tf {tw} Tw 110 620 Td (2008) Tj ( None) Tj ET"
        ));
        let tables = &a.pages[0].tables;
        assert_eq!(tables.len(), 1, "{tables:?}");
        let t = &tables[0];
        assert_eq!(t.rule, ethos_parser_core::TABLE_DETECTION_V14);
        assert_eq!((t.rows, t.columns), (2, 2));
        let mut cells: Vec<_> = t.cells.iter().collect();
        cells.sort_by_key(|c| (c.position.row, c.position.column));
        let none = runs(&a)
            .into_iter()
            .find(|r| r.text == " None")
            .expect("the run is drawn");
        (
            cells.iter().map(|c| c.text.clone()).collect(),
            none.locator.origin_x,
        )
    };
    // `N` stands at 315pt: the run's ink is in the second column.
    let (wide, origin) = cells(180);
    assert_eq!(wide, ["Year", "Fee", "2008", " None"]);
    assert!(
        origin < 30000,
        "the origin stays where the pen was: {origin}"
    );
    // `N` stands at 285pt, the word's end past 300: the run's first glyph is in the first.
    let (narrow, _) = cells(150);
    assert_eq!(narrow, ["Year", "Fee", "2008 None", ""]);
}

/// **A heading holds thirty words at most** (`type-size-v7`, decision #77): a unit of heading lines
/// past thirty words, counted as the units read its lines, is a lede set in display type, and its
/// lines are read as text and said so. Three 14-point lines of
/// thirty words over a body set at ten stay a heading; three of thirty-one, each line well short
/// of the cap, are a lede.
#[test]
fn a_unit_of_heading_lines_past_thirty_words_is_read_as_text() {
    let mut content = String::new();
    let mut line = |size: u32, y: u32, text: &str| {
        content.push_str(&format!(
            "BT /F1 {size} Tf 1 0 0 1 72 {y} Tm ({text}) Tj ET\n"
        ));
    };
    line(
        14,
        740,
        "Alpha bravo charlie delta echo foxtrot golf hotel india juliet",
    );
    line(
        14,
        722,
        "kilo lima mike november oscar papa quebec romeo sierra tango",
    );
    line(
        14,
        704,
        "uniform victor whiskey xray yankee zulu amber birch cedar dahlia",
    );
    for k in 0..12 {
        line(
            10,
            670 - 12 * k,
            "Body text set at ten points across the measure of the column.",
        );
    }
    line(14, 500, "Lede aa bb cc dd ee ff gg hh ii");
    line(14, 482, "jj kk ll mm nn oo pp qq rr ss");
    line(14, 464, "tt uu vv ww xx yy zz ab ac ad ae");
    for k in 0..12 {
        line(
            10,
            430 - 12 * k,
            "More body text set at ten points across the column measure.",
        );
    }
    let a = helvetica_letter_page(&content);
    let flagged = |start: &str| -> Vec<bool> {
        runs(&a)
            .iter()
            .filter(|r| !r.text.trim().is_empty())
            .skip_while(|r| !r.text.starts_with(start))
            .take(3)
            .map(|r| r.inferred_heading)
            .collect()
    };
    assert_eq!(
        flagged("Alpha"),
        [true, true, true],
        "thirty words are a heading"
    );
    assert_eq!(
        flagged("Lede"),
        [false, false, false],
        "thirty-one are a lede"
    );
    let detail = limitation_detail(&a, ethos_parser_core::codes::HEADINGS_INFERRED_FROM_TYPE)
        .expect("the inference is declared");
    assert!(detail.starts_with("3 line(s)"), "{detail}");
    assert!(detail.contains("3 further line(s)"), "{detail}");
}

/// **A CJK font's CIDs read through Adobe's table for its collection** (`annex-d-encodings-5`,
/// decision #78), end to end: a Type 0 font under `/Identity-H` with no `/ToUnicode`, its
/// descendant naming `Adobe-Japan1`, draws CIDs 34 and 35 — read as `AB`. Named `Adobe-Identity`,
/// whose CIDs are the subset font's own, nothing decodes and the document is refused.
#[test]
fn an_adobe_japan1_font_s_cids_read_through_adobe_s_table() {
    let content = "BT /F1 12 Tf 1 0 0 1 72 720 Tm <00220023> Tj ET";
    let page = |ordering: &str| {
        let objects: Vec<Vec<u8>> = vec![
            b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] \
               /Resources << /Font << /F1 5 0 R >> >> /Contents 4 0 R >>"
                .to_vec(),
            format!(
                "<< /Length {} >>\nstream\n{content}\nendstream",
                content.len()
            )
            .into_bytes(),
            b"<< /Type /Font /Subtype /Type0 /BaseFont /KozMinPr6N-Regular \
               /Encoding /Identity-H /DescendantFonts [6 0 R] >>"
                .to_vec(),
            format!(
                "<< /Type /Font /Subtype /CIDFontType0 /BaseFont /KozMinPr6N-Regular \
                 /CIDSystemInfo << /Registry (Adobe) /Ordering ({ordering}) /Supplement 6 >> \
                 /DW 1000 >>"
            )
            .into_bytes(),
        ];
        let profile = Profile::default();
        let d = Document::open_bytes(&pdf_from_objects(&objects), &profile).expect("opens");
        ethos_parser_pdf::extract(&d, &profile)
    };
    let a = page("Japan1").expect("extracts");
    let text: String = runs(&a).iter().map(|r| r.text.as_str()).collect();
    assert_eq!(text, "AB");
    assert!(
        page("Identity").is_err(),
        "Adobe-Identity names no published table: nothing decodes, so the document is refused"
    );
}

/// **A font under a `Uni*-UCS2` or `Uni*-UTF16` CMap reads its codes as the characters they are**
/// (decision #196, `annex-d-encodings-6`). PDF 32000-1 Table 118 names eighteen predefined CMaps
/// whose codes are Unicode, so no vendored table is needed for the text. A UTF-16 surrogate pair is
/// one four-byte code; a surrogate standing alone is no character, so its run is omitted and
/// counted. The CIDs `/W` is keyed by need the CMap file, so no run carries an advance, and
/// `font-widths-absent` says so. Any other predefined CMap is still refused.
#[test]
fn a_font_under_a_unicode_cmap_reads_its_codes_as_unicode() {
    let content = "BT /F1 12 Tf 1 0 0 1 72 720 Tm <4E2D65870041> Tj ET \
                   BT /F2 12 Tf 1 0 0 1 72 700 Tm <D840DC000042> Tj ET \
                   BT /F2 12 Tf 1 0 0 1 72 680 Tm <D8000043> Tj ET";
    let extract = |ucs2: &str| {
        let objects: Vec<Vec<u8>> = vec![
            b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] \
               /Resources << /Font << /F1 5 0 R /F2 6 0 R >> >> /Contents 4 0 R >>"
                .to_vec(),
            format!(
                "<< /Length {} >>\nstream\n{content}\nendstream",
                content.len()
            )
            .into_bytes(),
            format!(
                "<< /Type /Font /Subtype /Type0 /BaseFont /STSong /Encoding /{ucs2} \
                 /DescendantFonts [7 0 R] >>"
            )
            .into_bytes(),
            b"<< /Type /Font /Subtype /Type0 /BaseFont /STSong /Encoding /UniGB-UTF16-H \
               /DescendantFonts [7 0 R] >>"
                .to_vec(),
            b"<< /Type /Font /Subtype /CIDFontType2 /BaseFont /STSong \
               /CIDSystemInfo << /Registry (Adobe) /Ordering (GB1) /Supplement 5 >> \
               /W [1 [500 600]] >>"
                .to_vec(),
        ];
        let profile = Profile::default();
        let d = Document::open_bytes(&pdf_from_objects(&objects), &profile).expect("opens");
        ethos_parser_pdf::extract(&d, &profile)
    };
    let a = extract("UniGB-UCS2-H").expect("extracts");
    assert_eq!(
        runs(&a)
            .iter()
            .map(|r| (r.text.as_str(), r.locator.advance.is_some()))
            .collect::<Vec<_>>(),
        [("中文A", false), ("\u{20000}B", false)]
    );
    let codes: Vec<&str> = a
        .assurance
        .limitations
        .iter()
        .map(|l| l.code.as_str())
        .collect();
    assert!(codes.contains(&"broken-font-encoding"), "{codes:?}");
    assert!(codes.contains(&"font-widths-absent"), "{codes:?}");
    assert!(
        !codes.contains(&"composite-font-codes-from-tounicode"),
        "these codes are split by the CMap's own codespace: {codes:?}"
    );
    // Written down the page, the same codes are the same characters, and no box is built for
    // either direction (decision #80).
    let v = extract("UniGB-UCS2-V").expect("extracts");
    assert_eq!(
        runs(&v).iter().map(|r| r.text.as_str()).collect::<Vec<_>>(),
        ["中文A", "\u{20000}B"]
    );
    assert!(
        extract("GBK-EUC-H").is_err(),
        "a predefined CMap whose codes are not Unicode is still refused"
    );
}

/// **A run shown in a font under `/Identity-V` carries no advance and no box** (decision #80,
/// `advance-over-font-envelope-v2`). Such a font writes down the page: PDF 32000-1 §9.7.4.3 moves
/// its pen by `/W2` and `/DW2`, which this profile does not read, and `-v1` advanced it along x by
/// `/W`, so `AB` got a measured box 11 pt across the page where its glyphs stack down it. The same
/// font under `/Identity-H` is the control: its box stands, and the next string starts where `AB`
/// ends. Under `/Identity-V` the pen does not travel, as over any code of no known width, so `C` is
/// reported where `AB` starts, as the declaration says.
#[test]
fn a_run_in_a_font_that_writes_down_the_page_carries_no_advance_and_no_box() {
    let content = "BT /F1 10 Tf 1 0 0 1 300 700 Tm <00010002> Tj <0003> Tj ET";
    let cmap = "begincmap\n1 begincodespacerange <0000> <FFFF> endcodespacerange\n\
                3 beginbfchar\n<0001> <0041>\n<0002> <0042>\n<0003> <0043>\nendbfchar\nendcmap";
    let extract = |encoding: &str| {
        let objects: Vec<Vec<u8>> = vec![
            b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] \
               /Resources << /Font << /F1 5 0 R >> >> /Contents 4 0 R >>"
                .to_vec(),
            format!(
                "<< /Length {} >>\nstream\n{content}\nendstream",
                content.len()
            )
            .into_bytes(),
            format!(
                "<< /Type /Font /Subtype /Type0 /BaseFont /ProbeCID /Encoding /{encoding} \
                 /DescendantFonts [6 0 R] /ToUnicode 8 0 R >>"
            )
            .into_bytes(),
            b"<< /Type /Font /Subtype /CIDFontType2 /BaseFont /ProbeCID /CIDSystemInfo \
               << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor 7 0 R \
               /DW 1000 /W [1 [500 600 700]] >>"
                .to_vec(),
            b"<< /Type /FontDescriptor /FontName /ProbeCID /Flags 4 /FontBBox [0 -200 1000 800] \
               /ItalicAngle 0 /Ascent 800 /Descent -200 /CapHeight 700 /StemV 80 >>"
                .to_vec(),
            format!("<< /Length {} >>\nstream\n{cmap}\nendstream", cmap.len()).into_bytes(),
        ];
        extracted(&pdf_from_objects(&objects)).expect("extracts")
    };
    let run = |a: &ExtractArtifact, text: &str| {
        let r: Vec<_> = runs(a).into_iter().filter(|r| r.text == text).collect();
        assert_eq!(r.len(), 1, "one run reads {text:?}");
        r[0].clone()
    };
    let absent = ethos_parser_pdf::limitations::FONT_WIDTHS_ABSENT;

    let across = extract("Identity-H");
    let (ab, c) = (run(&across, "AB"), run(&across, "C"));
    assert_eq!(
        ab.locator.advance,
        Some(1_100),
        "500 + 600 glyph units at 10 pt"
    );
    assert_eq!(ab.geometry.measured().map(|b| b.x1() - b.x0()), Some(1_100));
    assert_eq!(c.locator.origin_x, ab.locator.origin_x + 1_100);
    assert_eq!(limitation_detail(&across, absent), None);

    let down = extract("Identity-V");
    let (ab, c) = (run(&down, "AB"), run(&down, "C"));
    assert_eq!(
        ab.locator.advance, None,
        "/W is not how far this pen travels"
    );
    assert_eq!(
        ab.geometry,
        GeometryPresence::Absent(GeometryAbsence::NotReportedByReader),
        "no box laid across the page where the glyphs stack down it"
    );
    assert_eq!(
        (c.locator.origin_x, c.locator.origin_y),
        (ab.locator.origin_x, ab.locator.origin_y),
        "the pen does not travel over glyphs of no known advance, as the declaration says"
    );
    let detail = limitation_detail(&down, absent).expect("the absence is declared");
    assert!(
        detail.contains("/Identity-V, which writes down the page"),
        "{detail}"
    );
}
