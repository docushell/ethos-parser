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

//! Auto-tagging S2: the writer, through the public surface (`docs/24-AUTO-TAGGING-MILESTONES.md`
//! §S2 acceptance; `docs/23-AUTO-TAGGING-SCOPE.md` §3).
//!
//! `write_tags` is tested against the reader S1 shipped and the fixtures a human wrote in the
//! writer's shape, never against itself: the tree it emits is walked with `lopdf` and compared to
//! `engine-tagged-blocks`, and the bindings it produces are read back by `extract`. The refusals
//! are made from the fixtures that carry each shape. The self-check is exercised on mutated bytes
//! in `tagging.rs`'s own tests, because it is crate-private.
//!
//! Fixtures resolve through `fixtures/manifest.json`'s roots. **A missing fixture is a failure,
//! never a skip.**

use std::collections::BTreeMap;
use std::path::PathBuf;

use ethos_parser_core::{codes, DerivationClass, EngineError, Profile, StructuralLocator};
use ethos_parser_pdf::{write_tags, Document, ExtractArtifact, TAGS_ARTIFACT_TYPE};
use lopdf::content::Operation;
use lopdf::{dictionary, Dictionary, Object, ObjectId, Stream};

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

fn corpus_root(name: &str) -> PathBuf {
    let manifest: serde_json::Value = serde_json::from_slice(
        &std::fs::read(repo_root().join("fixtures/manifest.json")).expect("manifest readable"),
    )
    .expect("manifest is valid JSON");
    let decl = &manifest["roots"][name];
    match decl["env"].as_str().and_then(|e| std::env::var(e).ok()) {
        Some(v) => PathBuf::from(v),
        None => repo_root().join(decl["default"].as_str().expect("default")),
    }
}

fn fixture(root: &str, rel: &str) -> Vec<u8> {
    let p = corpus_root(root).join(rel);
    std::fs::read(&p).unwrap_or_else(|e| {
        panic!(
            "fixture `{rel}` missing at {}: {e}. A missing fixture is a failure, never a skip.",
            p.display()
        )
    })
}

fn engine_fixture(name: &str) -> Vec<u8> {
    fixture("engine", &format!("{name}/document.pdf"))
}

/// A hand-written `engine-tagged-*` fixture with its `/Rule` naming the rule this build writes.
///
/// The fixtures were written under `gutter-columns-v3` and stay so, because they are also the
/// files an earlier build tagged, which `tagging_read.rs` requires the reader to keep accepting.
/// `gutter-columns-v4` and `-v5` moved the profile's id and the writer writes the profile's id. The swap is
/// the same length, so the file's own offsets hold, and the rule id is the only byte string the
/// comparison lets differ.
fn under_this_rule(mut bytes: Vec<u8>) -> Vec<u8> {
    let from = b"(gutter-columns-v3)".as_slice();
    let to = format!("({})", Profile::default().reading_order_rule);
    assert_eq!(from.len(), to.len(), "a same-length swap keeps the offsets");
    let mut swapped = 0;
    let mut i = 0;
    while i + from.len() <= bytes.len() {
        if bytes[i..].starts_with(from) {
            bytes[i..i + from.len()].copy_from_slice(to.as_bytes());
            swapped += 1;
            i += from.len();
        } else {
            i += 1;
        }
    }
    assert!(
        swapped > 0,
        "the fixture names the rule it was written under"
    );
    bytes
}

// -------------------------------------------------------------------------------------------
// Helpers
// -------------------------------------------------------------------------------------------

fn open(bytes: &[u8]) -> Document {
    Document::open_bytes(bytes, &Profile::default()).expect("the document opens")
}

fn tag(bytes: &[u8]) -> Result<Vec<u8>, EngineError> {
    write_tags(&open(bytes), &Profile::default())
}

fn tagged(name: &str) -> Vec<u8> {
    tag(&engine_fixture(name)).unwrap_or_else(|e| panic!("{name} tags cleanly: {e}"))
}

fn extract(bytes: &[u8]) -> ExtractArtifact {
    ethos_parser_pdf::extract(&open(bytes), &Profile::default()).expect("extracts")
}

/// What the reader says about a document: every run's text and address, and the limitations.
#[derive(Debug, PartialEq, Eq)]
struct Read {
    bindings: Vec<(String, Option<StructuralLocator>, Option<i64>)>,
    limitations: Vec<String>,
}

fn read(bytes: &[u8]) -> Read {
    let a = extract(bytes);
    Read {
        bindings: a
            .runs()
            .map(|r| (r.text.clone(), r.structural.clone(), r.mcid))
            .collect(),
        limitations: a
            .assurance
            .limitations
            .iter()
            .map(|l| format!("{}: {}", l.code, l.detail))
            .collect(),
    }
}

fn codes_of(a: &ExtractArtifact) -> Vec<&str> {
    a.assurance
        .limitations
        .iter()
        .map(|l| l.code.as_str())
        .collect()
}

/// One run's text record: page, text, origin, advance, font size, codes.
type RunRecord = (u32, String, i64, i64, Option<i64>, i64, Vec<u32>);

/// The text record of an extract: what the round trip must keep, run for run.
fn text_record(a: &ExtractArtifact) -> Vec<RunRecord> {
    a.pages
        .iter()
        .flat_map(|p| {
            p.runs.iter().map(move |r| {
                (
                    p.index,
                    r.text.clone(),
                    r.locator.origin_x,
                    r.locator.origin_y,
                    r.locator.advance,
                    r.font_size,
                    r.char_codes.clone(),
                )
            })
        })
        .collect()
}

fn catalog(doc: &lopdf::Document) -> Dictionary {
    doc.catalog().expect("a catalog").clone()
}

fn resolved(doc: &lopdf::Document, o: &Object) -> Object {
    doc.dereference(o).expect("resolves").1.clone()
}

fn dict(doc: &lopdf::Document, o: &Object) -> Dictionary {
    resolved(doc, o).as_dict().expect("a dictionary").clone()
}

fn name(o: &Object) -> String {
    String::from_utf8_lossy(o.as_name().expect("a name")).into_owned()
}

/// One structure element as a test compares it: its role, its attribute (sorted, values
/// rendered by `Debug`, the `/Rule` string by its bytes), whether it names a page, and the
/// marked-content ids its `/K` cites in order. Object numbers are left out on purpose: the
/// writer's and the hand-written fixture's differ and mean nothing.
#[derive(Debug, PartialEq, Eq)]
struct Element {
    role: String,
    attribute: Vec<(String, String)>,
    has_page: bool,
    ids: Vec<i64>,
    kids: Vec<Element>,
}

fn element(doc: &lopdf::Document, o: &Object) -> Element {
    let d = dict(doc, o);
    let attribute = match d.get(b"A") {
        Ok(a) => {
            let mut pairs: Vec<(String, String)> = dict(doc, a)
                .iter()
                .map(|(k, v)| {
                    let key = String::from_utf8_lossy(k).into_owned();
                    let value = match v {
                        Object::String(bytes, _) => {
                            format!("({})", String::from_utf8_lossy(bytes))
                        }
                        other => format!("{other:?}"),
                    };
                    (key, value)
                })
                .collect();
            pairs.sort();
            pairs
        }
        Err(_) => Vec::new(),
    };
    let mut ids = Vec::new();
    let mut kids = Vec::new();
    let mut take = |item: &Object| match resolved(doc, item) {
        Object::Integer(id) => ids.push(id),
        Object::Dictionary(_) => kids.push(element(doc, item)),
        other => panic!("a /K item that is neither an id nor an element: {other:?}"),
    };
    match d.get(b"K") {
        Ok(Object::Array(items)) => items.iter().for_each(&mut take),
        Ok(single) => take(single),
        Err(_) => {}
    }
    Element {
        role: name(d.get(b"S").expect("an element has /S")),
        attribute,
        has_page: d.get(b"Pg").is_ok(),
        ids,
        kids,
    }
}

/// The tree as a test compares it: the root's elements, and the parent tree as
/// `key -> [element role and its position among the /Document's kids, per id]`.
#[derive(Debug, PartialEq, Eq)]
struct Tree {
    elements: Vec<Element>,
    parent_tree: Vec<(i64, Vec<(String, usize)>)>,
    next_key: i64,
}

fn tree(bytes: &[u8]) -> Tree {
    let doc = lopdf::Document::load_mem(bytes).expect("lopdf loads");
    let root = dict(&doc, catalog(&doc).get(b"StructTreeRoot").expect("a tree"));
    assert_eq!(name(root.get(b"Type").unwrap()), "StructTreeRoot");
    let root_kids: Vec<Object> = match root.get(b"K").expect("the root has kids") {
        Object::Array(items) => items.clone(),
        single => vec![single.clone()],
    };
    let elements: Vec<Element> = root_kids.iter().map(|k| element(&doc, k)).collect();
    // The document element's kids by object id, so a parent-tree entry can be named by position.
    let document = dict(&doc, &root_kids[0]);
    let div_ids: Vec<ObjectId> = match document.get(b"K").unwrap() {
        Object::Array(items) => items
            .iter()
            .map(|i| i.as_reference().expect("a /Div is an indirect object"))
            .collect(),
        single => vec![single.as_reference().unwrap()],
    };
    let parent_tree = dict(&doc, root.get(b"ParentTree").expect("a parent tree"));
    let nums = parent_tree.get(b"Nums").unwrap().as_array().unwrap();
    let mut entries = Vec::new();
    for pair in nums.chunks(2) {
        let key = pair[0].as_i64().unwrap();
        let refs: Vec<(String, usize)> = pair[1]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| {
                let id = r.as_reference().unwrap();
                let position = div_ids.iter().position(|d| *d == id).expect("a /Div");
                (name(dict(&doc, r).get(b"S").unwrap()), position)
            })
            .collect();
        entries.push((key, refs));
    }
    Tree {
        elements,
        parent_tree: entries,
        next_key: root.get(b"ParentTreeNextKey").unwrap().as_i64().unwrap(),
    }
}

/// The output page's operations, decoded by lopdf.
fn page_ops(bytes: &[u8], page: u32) -> Vec<Operation> {
    let doc = lopdf::Document::load_mem(bytes).expect("lopdf loads");
    let id = doc.get_pages()[&page];
    lopdf::content::Content::decode(&doc.get_page_content(id))
        .expect("decodes")
        .operations
}

fn page_tokens(bytes: &[u8], page: u32) -> Vec<String> {
    let doc = lopdf::Document::load_mem(bytes).expect("lopdf loads");
    let id = doc.get_pages()[&page];
    String::from_utf8_lossy(&doc.get_page_content(id))
        .split_whitespace()
        .map(str::to_owned)
        .collect()
}

/// A written sequence read back out of the operations: its id, the operations it encloses, and
/// the tag of the frame it opened inside, if any.
#[derive(Debug)]
struct Written {
    mcid: i64,
    first: usize,
    last: usize,
    inside: Option<String>,
}

fn written_sequences(ops: &[Operation]) -> Vec<Written> {
    let mut stack: Vec<(String, Option<(i64, usize)>)> = Vec::new();
    let mut out = Vec::new();
    for (i, op) in ops.iter().enumerate() {
        match op.operator.as_str() {
            "BDC" | "BMC" => {
                let tag = op
                    .operands
                    .first()
                    .and_then(|o| o.as_name().ok())
                    .map(|n| String::from_utf8_lossy(n).into_owned())
                    .unwrap_or_default();
                let written = match op.operands.get(1) {
                    Some(Object::Dictionary(d)) if tag == "Div" => d
                        .get(b"MCID")
                        .ok()
                        .and_then(|m| m.as_i64().ok())
                        .map(|m| (m, i)),
                    _ => None,
                };
                stack.push((tag, written));
            }
            "EMC" => {
                let (_, written) = stack.pop().expect("frames are balanced");
                if let Some((mcid, opened)) = written {
                    out.push(Written {
                        mcid,
                        first: opened + 1,
                        last: i - 1,
                        inside: stack.last().map(|(tag, _)| tag.clone()),
                    });
                }
            }
            _ => {}
        }
    }
    out.sort_by_key(|w| w.first);
    out
}

fn operator_at(ops: &[Operation], operator: &str, tag: Option<&str>) -> usize {
    ops.iter()
        .position(|o| {
            o.operator == operator
                && tag.is_none_or(|t| {
                    o.operands.first() == Some(&Object::Name(t.as_bytes().to_vec()))
                })
        })
        .unwrap_or_else(|| panic!("no `{operator}` {tag:?}"))
}

fn mcids(a: &ExtractArtifact) -> Vec<(u32, String, Option<i64>)> {
    a.pages
        .iter()
        .flat_map(|p| {
            p.runs
                .iter()
                .map(move |r| (p.index, r.text.clone(), r.mcid))
        })
        .collect()
}

fn declaration<'a>(a: &'a ExtractArtifact, code: &str) -> &'a ethos_parser_core::Limitation {
    a.assurance
        .limitations
        .iter()
        .find(|l| l.code == code)
        .unwrap_or_else(|| panic!("`{code}` is declared"))
}

// -------------------------------------------------------------------------------------------
// The tests
// -------------------------------------------------------------------------------------------

/// **The writer emits the reader's fixture shape** (acceptance 1).
///
/// `write_tags` on `leading-gap-two-blocks` produces a tree whose elements, roles, attributes
/// and `/K` ids, and whose parent tree, are `engine-tagged-blocks`'s, and whose runs read back
/// with the same bindings and the same declarations — a file a human wrote before the writer
/// existed, so a mistake the two might share cannot pass.
#[test]
fn the_writer_emits_the_readers_fixture_shape() {
    let written = tagged("leading-gap-two-blocks");
    let by_hand = under_this_rule(engine_fixture("engine-tagged-blocks"));

    assert_eq!(
        tree(&written),
        tree(&by_hand),
        "the structure tree, element by element"
    );
    let expected_tree = Tree {
        elements: vec![Element {
            role: "Document".into(),
            attribute: vec![
                ("Derivation".into(), "/Computed".into()),
                ("O".into(), "/EthosParser".into()),
                ("Rule".into(), "(gutter-columns-v5)".into()),
            ],
            has_page: false,
            ids: vec![],
            kids: vec![
                Element {
                    role: "Div".into(),
                    attribute: vec![
                        ("Derivation".into(), "/Computed".into()),
                        ("O".into(), "/EthosParser".into()),
                        ("Rule".into(), "(gutter-columns-v5)".into()),
                    ],
                    has_page: true,
                    ids: vec![0],
                    kids: vec![],
                },
                Element {
                    role: "Div".into(),
                    attribute: vec![
                        ("Derivation".into(), "/Computed".into()),
                        ("O".into(), "/EthosParser".into()),
                        ("Rule".into(), "(gutter-columns-v5)".into()),
                    ],
                    has_page: true,
                    ids: vec![1],
                    kids: vec![],
                },
            ],
        }],
        parent_tree: vec![(0, vec![("Div".into(), 0), ("Div".into(), 1)])],
        next_key: 1,
    };
    assert_eq!(tree(&written), expected_tree, "and the shape spelled out");

    assert_eq!(
        read(&written),
        read(&by_hand),
        "the reader binds and declares both alike"
    );
    let a = extract(&written);
    for (i, run) in a.runs().enumerate() {
        match &run.structural {
            Some(StructuralLocator::PdfTagged(t)) => {
                assert_eq!(t.derivation, DerivationClass::Computed, "run {i}");
                assert_eq!(t.role_path, ["Document", "Div"], "run {i}");
                assert_eq!(t.mcid, if i < 3 { 0 } else { 1 }, "run {i}");
            }
            other => panic!("run {i} is not bound: {other:?}"),
        }
    }
    let written_doc = lopdf::Document::load_mem(&written).unwrap();
    let page = written_doc.get_pages()[&1];
    assert_eq!(
        written_doc
            .get_dictionary(page)
            .unwrap()
            .get(b"StructParents")
            .ok(),
        Some(&Object::Integer(0))
    );
}

/// **The content stream is the source's with the sequences inserted and nothing else changed**
/// (scope §3.5). Removing the inserted token groups from the tagged page gives the untagged
/// page's bytes back; the page has exactly one `FlateDecode` stream; the superseded stream is
/// gone from the object map.
#[test]
fn the_page_is_one_flate_stream_holding_the_source_bytes_plus_the_inserted_tokens() {
    let source = engine_fixture("leading-gap-two-blocks");
    let written = tagged("leading-gap-two-blocks");
    let before = lopdf::Document::load_mem(&source).unwrap();
    let after = lopdf::Document::load_mem(&written).unwrap();
    let page_before = before.get_pages()[&1];
    let page_after = after.get_pages()[&1];

    let old_streams = before.get_page_contents(page_before);
    let new_streams = after.get_page_contents(page_after);
    assert_eq!(old_streams.len(), 1);
    assert_eq!(new_streams.len(), 1, "one stream per rewritten page");
    assert_ne!(
        old_streams[0], new_streams[0],
        "a new object, never the old one edited"
    );
    assert!(
        after.get_object(old_streams[0]).is_err(),
        "the superseded stream is removed from the object map"
    );
    let stream = after
        .get_object(new_streams[0])
        .unwrap()
        .as_stream()
        .unwrap();
    assert_eq!(
        stream.dict.get(b"Filter").unwrap(),
        &Object::Name(b"FlateDecode".to_vec())
    );
    assert_eq!(
        stream.dict.get(b"Length").unwrap().as_i64().unwrap() as usize,
        stream.content.len(),
        "/Length is the stream's own length"
    );

    let original = String::from_utf8(before.get_page_content(page_before)).unwrap();
    let spliced = String::from_utf8(after.get_page_content(page_after)).unwrap();
    assert_ne!(original, spliced);
    let stripped = spliced
        .replace("/Div <</MCID 0>> BDC\n", "")
        .replace("/Div <</MCID 1>> BDC\n", "")
        .replace("\nEMC", "");
    // The one byte beside the inserted tokens: the `\n` `get_page_content` puts after every
    // stream, which the writer reads as part of the page's buffer and therefore emits inside the
    // single stream the page ends up with (scope §3.5 says so).
    assert_eq!(
        stripped,
        format!("{original}\n"),
        "every source byte survives in order; only the inserted tokens and the separator differ"
    );
    assert_eq!(
        spliced,
        "BT /F1 12 Tf /Div <</MCID 0>> BDC\n1 0 0 1 72 700 Tm (Water finds its level) Tj 1 0 0 \
         1 72 686 Tm (and stone keeps its shape) Tj 1 0 0 1 72 672 Tm (through the long season) \
         Tj\nEMC /Div <</MCID 1>> BDC\n1 0 0 1 72 644 Tm (Wind moves the grass) Tj 1 0 0 1 72 \
         630 Tm (and light moves the shade) Tj 1 0 0 1 72 616 Tm (across the open field) \
         Tj\nEMC ET\n\n",
        "each sequence opens before its block's first Tm and closes after its last Tj; the \
         trailing newlines are the one the source stream ended with and the separator \
         `get_page_content` adds"
    );
}

/// **The catalog stamp says what the tags were computed from** (scope §3.3), and `/MarkInfo`
/// is never written — one already there is left exactly as found.
#[test]
fn the_stamp_names_the_source_and_the_profile_and_no_mark_info_is_written() {
    let source = engine_fixture("leading-gap-two-blocks");
    let doc = open(&source);
    let profile = Profile::default();
    let written = write_tags(&doc, &profile).expect("tags");
    let out = lopdf::Document::load_mem(&written).unwrap();
    let cat = catalog(&out);
    let stamp = dict(&out, cat.get(b"EthosParserTags").expect("the stamp"));
    let text = |key: &[u8]| {
        String::from_utf8_lossy(stamp.get(key).unwrap().as_str().unwrap()).into_owned()
    };
    assert_eq!(text(b"ArtifactType"), TAGS_ARTIFACT_TYPE);
    assert_eq!(TAGS_ARTIFACT_TYPE, "ethos.parser.tags.v0");
    assert_eq!(text(b"SourceSha256"), doc.source_sha256().as_str());
    assert_eq!(
        text(b"ProfileSha256"),
        profile.profile_sha256().unwrap().as_str()
    );
    assert_eq!(text(b"ParserVersion"), profile.parser_version);
    assert!(cat.get(b"MarkInfo").is_err(), "no /MarkInfo is written");

    // A /MarkInfo the source already carries survives byte for byte in meaning.
    let mut with_mark_info = lopdf::Document::load_mem(&source).unwrap();
    let mut info = Dictionary::new();
    info.set("Marked", Object::Boolean(false));
    with_mark_info
        .catalog_mut()
        .unwrap()
        .set("MarkInfo", Object::Dictionary(info.clone()));
    let mut bytes = Vec::new();
    with_mark_info.save_to(&mut bytes).unwrap();
    let written = tag(&bytes).expect("tags");
    let out = lopdf::Document::load_mem(&written).unwrap();
    assert_eq!(
        catalog(&out).get(b"MarkInfo").ok(),
        Some(&Object::Dictionary(info)),
        "left as found"
    );
}

/// **Two writes agree byte for byte** (acceptance 3): on one handle twice, on two handles, on
/// the two-column fixture, and on a real producer's untagged document from the oracle corpus.
#[test]
fn a_tagged_document_is_byte_identical_across_runs() {
    for (label, bytes) in [
        (
            "leading-gap-two-blocks",
            engine_fixture("leading-gap-two-blocks"),
        ),
        ("two-column-15-lines", engine_fixture("two-column-15-lines")),
        (
            "foreign/opendataloader/real",
            fixture("conformance", "foreign/opendataloader/real/source.pdf"),
        ),
    ] {
        let doc = open(&bytes);
        let first =
            write_tags(&doc, &Profile::default()).unwrap_or_else(|e| panic!("{label}: {e}"));
        let second = write_tags(&doc, &Profile::default()).unwrap();
        assert!(first == second, "{label}: the same handle, twice");
        let third = tag(&bytes).unwrap();
        assert!(first == third, "{label}: a fresh handle");
        assert!(first.starts_with(b"%PDF"), "{label}: a PDF");
    }
}

/// **A tagged document is refused** (acceptance 4), with the fills-absence reason, before any
/// byte is written — and so is the writer's own output (S3's `a_second_write_is_refused`,
/// held here because the writer is where it belongs).
#[test]
fn a_tagged_document_is_refused() {
    for name in [
        "tagged-structure-roles",
        "engine-tagged-blocks",
        "tagged-table-agrees",
    ] {
        let e = tag(&engine_fixture(name)).expect_err("a tree is present");
        assert_eq!(e.code(), "unsupported", "{name}: {e}");
        assert!(
            e.to_string()
                .starts_with("unsupported tagging: the catalog declares /StructTreeRoot: a written tag fills absence only"),
            "{name}: {e}"
        );
    }
}

#[test]
fn a_second_write_is_refused() {
    let once = tagged("leading-gap-two-blocks");
    let e = tag(&once).expect_err("the output carries a tree");
    assert_eq!(e.code(), "unsupported");
    assert!(e.to_string().contains("fills absence only"), "{e}");
}

/// **The round trip on the four untagged fixtures S3's first test names**: tag, extract the
/// tagged bytes, every run binds `pdf_tagged` with `derivation: computed`, the text record is
/// the source's run for run, and the artifact declares the engine-written tree and not an
/// untagged document.
#[test]
fn the_round_trip_keeps_the_text_record_and_binds_every_run_computed() {
    for name in [
        "leading-gap-two-blocks",
        "two-column-15-lines",
        "untagged-shredded-line",
        "markdown-two-blocks",
    ] {
        let source = engine_fixture(name);
        let before = extract(&source);
        let written = tag(&source).unwrap_or_else(|e| panic!("{name}: {e}"));
        let after = extract(&written);
        assert_eq!(
            text_record(&after),
            text_record(&before),
            "{name}: the text record is unchanged"
        );
        // And every other field of every page record — box, rotation, images, tables, tagged
        // tables, objects — so the round trip is checked on the whole page, not the runs alone.
        assert_eq!(after.pages.len(), before.pages.len(), "{name}");
        for (was, now) in before.pages.iter().zip(&after.pages) {
            let mut was = was.clone();
            let mut now = now.clone();
            was.runs.clear();
            now.runs.clear();
            assert_eq!(now, was, "{name} page {}: every field but runs", was.index);
        }
        assert!(after.runs().count() > 0, "{name}: the fixture shows text");
        let mut ids: BTreeMap<u32, Vec<i64>> = BTreeMap::new();
        for page in &after.pages {
            for run in &page.runs {
                match &run.structural {
                    Some(StructuralLocator::PdfTagged(t)) => {
                        assert_eq!(t.derivation, DerivationClass::Computed, "{name}");
                        assert_eq!(t.role_path, ["Document", "Div"], "{name}");
                        assert_eq!(run.mcid, Some(t.mcid), "{name}");
                        assert_eq!(
                            run.derivation,
                            DerivationClass::Extracted,
                            "{name}: the text was read"
                        );
                        ids.entry(page.index).or_default().push(t.mcid);
                    }
                    other => panic!("{name}: `{}` is not bound: {other:?}", run.text),
                }
            }
        }
        for (page, mut page_ids) in ids {
            page_ids.sort_unstable();
            page_ids.dedup();
            assert_eq!(
                page_ids,
                (0..page_ids.len() as i64).collect::<Vec<_>>(),
                "{name} page {page}: ids are dense from 0"
            );
        }
        let codes = codes_of(&after);
        assert!(
            codes.contains(&codes::STRUCTURE_TREE_ENGINE_WRITTEN),
            "{name}: {codes:?}"
        );
        for absent in [
            codes::UNTAGGED_STRUCTURE_TREE_ABSENT,
            codes::STRUCTURE_MCID_UNBOUND,
            codes::STRUCTURE_ITEM_WITHOUT_CONTENT,
        ] {
            assert!(!codes.contains(&absent), "{name}: {codes:?}");
        }
        assert!(
            codes_of(&before).contains(&codes::UNTAGGED_STRUCTURE_TREE_ABSENT),
            "{name}: the source was untagged"
        );
        // Every other declaration is the source's.
        let without = |a: &ExtractArtifact| -> Vec<String> {
            a.assurance
                .limitations
                .iter()
                .filter(|l| {
                    l.code != codes::UNTAGGED_STRUCTURE_TREE_ABSENT
                        && l.code != codes::STRUCTURE_TREE_ENGINE_WRITTEN
                })
                .map(|l| format!("{}: {}", l.code, l.detail))
                .collect()
        };
        assert_eq!(without(&after), without(&before), "{name}");
    }
}

/// **The declaration names what the writer wrote**: on the two-column page, three elements
/// (the `/Document` and one `/Div` per band) and fifteen runs, and the `/Div` order is the
/// reading order — the left column's element first, holding id 1, because the right column
/// was written first and took id 0.
#[test]
fn the_two_column_page_gets_one_div_per_band_in_reading_order() {
    let written = tagged("two-column-15-lines");
    let t = tree(&written);
    assert_eq!(t.elements.len(), 1);
    let document = &t.elements[0];
    assert_eq!(document.kids.len(), 2);
    assert_eq!(
        document.kids[0].ids,
        [1],
        "the left column, read first, written second"
    );
    assert_eq!(document.kids[1].ids, [0], "the right column, written first");
    assert_eq!(
        t.parent_tree,
        vec![(0, vec![("Div".into(), 1), ("Div".into(), 0)])]
    );
    let a = extract(&written);
    let declaration = a
        .assurance
        .limitations
        .iter()
        .find(|l| l.code == codes::STRUCTURE_TREE_ENGINE_WRITTEN)
        .expect("declared");
    for needle in [
        "3 of its 3 structure element(s)",
        "15 text run(s)",
        "gutter-columns-v5",
    ] {
        assert!(
            declaration.detail.contains(needle),
            "{}",
            declaration.detail
        );
    }
    // Reading order is what `extract` reports: the left column's runs first, each bound to
    // id 1 on the page.
    let runs: Vec<_> = a.runs().collect();
    assert_eq!(runs[0].text, "L1");
    assert_eq!(runs[0].mcid, Some(1));
    assert_eq!(runs[8].text, "R1");
    assert_eq!(runs[8].mcid, Some(0));
}

// -------------------------------------------------------------------------------------------
// The refusals and placements the writer's own fixtures hold (S2 acceptance)
// -------------------------------------------------------------------------------------------

/// **Ids in the content stream and no tree are refused, inline and by name** (scope §3.6, rows
/// two and three). The inline id is caught on the run the reader bound `pdf_mcid`; the named one
/// is caught by resolving the name the reader declares and does not read.
#[test]
fn ids_without_a_tree_are_refused() {
    let e = tag(&engine_fixture("untagged-mcid-no-tree")).expect_err("an inline id");
    assert_eq!(e.code(), "unsupported");
    assert!(
        e.to_string().starts_with(
            "unsupported tagging: page 1, run 1 `and stone keeps its shape` carries \
             marked-content id 0 and the document has no structure tree"
        ),
        "{e}"
    );
    let e = tag(&engine_fixture("untagged-mcid-by-name")).expect_err("an id by name");
    assert_eq!(e.code(), "unsupported");
    let msg = e.to_string();
    assert!(
        msg.starts_with("unsupported tagging: page 1, operation "),
        "{msg}"
    );
    assert!(
        msg.contains("`/P /MC0 BDC` names a property list that carries `/MCID`"),
        "{msg}"
    );
    // The reader itself read both pages without complaint: the refusal is the writer's.
    for name in ["untagged-mcid-no-tree", "untagged-mcid-by-name"] {
        assert_eq!(extract(&engine_fixture(name)).runs().count(), 6, "{name}");
    }
}

/// **A named list without an id is a frame, and the sequence sits inside it** (scope §3.4,
/// §3.6): on `untagged-oc-by-name` the writer tags cleanly, line 2's sequence opens as the next
/// operation after `/OC /oc1 BDC` and closes as the operation before the frame's `EMC`, and the
/// reader — binding by the innermost open sequence — binds line 2 computed under id 1, while the
/// named list is declared exactly as it is today.
#[test]
fn a_named_list_without_an_id_is_placed_inside() {
    let written = tagged("untagged-oc-by-name");
    let ops = page_ops(&written, 1);
    let seqs = written_sequences(&ops);
    assert_eq!(
        seqs.iter().map(|w| w.mcid).collect::<Vec<_>>(),
        [0, 1, 2, 3]
    );
    assert_eq!(seqs[1].inside.as_deref(), Some("OC"), "{seqs:?}");
    for other in [0, 2, 3] {
        assert_eq!(seqs[other].inside, None, "{seqs:?}");
    }
    let frame = operator_at(&ops, "BDC", Some("OC"));
    assert_eq!(
        seqs[1].first,
        frame + 2,
        "the written BDC follows the frame's"
    );
    assert_eq!(ops[seqs[1].last + 1].operator, "EMC", "the written EMC");
    assert_eq!(
        ops[seqs[1].last + 2].operator,
        "EMC",
        "and the frame's after it"
    );

    let t = tree(&written);
    assert_eq!(t.elements[0].kids.len(), 2);
    assert_eq!(t.elements[0].kids[0].ids, [0, 1, 2]);
    assert_eq!(t.elements[0].kids[1].ids, [3]);

    let a = extract(&written);
    assert_eq!(
        mcids(&a),
        [
            (1, "Water finds its level".into(), Some(0)),
            (1, "and stone keeps its shape".into(), Some(1)),
            (1, "through the long season".into(), Some(2)),
            (1, "Wind moves the grass".into(), Some(3)),
            (1, "and light moves the shade".into(), Some(3)),
            (1, "across the open field".into(), Some(3)),
        ]
    );
    for run in a.runs() {
        match &run.structural {
            Some(StructuralLocator::PdfTagged(t)) => {
                assert_eq!(t.derivation, DerivationClass::Computed)
            }
            other => panic!("`{}` is not bound: {other:?}", run.text),
        }
    }
    assert_eq!(
        *declaration(&a, codes::MCID_PROPERTY_LIST_BY_NAME),
        ethos_parser_pdf::limitations::mcid_property_list_by_name(1),
        "the frame is the document's, declared as any named list is"
    );
}

/// **An artifact run stays outside the tree** (scope §3.4): on `untagged-artifact-furniture`
/// the head is its own block and furniture entirely, so it gets no element, still binds
/// `pdf_artifact`, and its frame is enclosed by no written sequence; the two body blocks come
/// out as on the leading-gap page.
#[test]
fn an_artifact_run_stays_outside_the_tree() {
    let written = tagged("untagged-artifact-furniture");
    let a = extract(&written);
    let runs: Vec<_> = a.runs().collect();
    assert_eq!(runs.len(), 7);
    assert_eq!(runs[0].text, "Running head");
    assert_eq!(
        runs[0].structural,
        Some(StructuralLocator::PdfArtifact(
            ethos_parser_core::PdfArtifactLocator { mcid: None }
        ))
    );
    assert_eq!(runs[0].mcid, None);
    assert_eq!(
        runs[0].block,
        Some(1),
        "the head is block 1 by the leading-gap cut"
    );
    for (i, run) in runs.iter().enumerate().skip(1) {
        assert_eq!(run.mcid, Some(if i <= 3 { 0 } else { 1 }), "`{}`", run.text);
        assert!(
            matches!(&run.structural, Some(StructuralLocator::PdfTagged(t)) if t.derivation == DerivationClass::Computed),
            "`{}`",
            run.text
        );
    }
    let t = tree(&written);
    assert_eq!(t.elements[0].kids.len(), 2, "no element for the head");
    assert_eq!(t.elements[0].kids[0].ids, [0]);
    assert_eq!(t.elements[0].kids[1].ids, [1]);
    let detail = &declaration(&a, codes::STRUCTURE_TREE_ENGINE_WRITTEN).detail;
    assert!(
        detail.contains("3 of its 3 structure element(s)"),
        "{detail}"
    );
    assert!(detail.contains("6 text run(s)"), "{detail}");

    let ops = page_ops(&written, 1);
    let seqs = written_sequences(&ops);
    let artifact = operator_at(&ops, "BMC", Some("Artifact"));
    assert!(
        seqs.iter().all(|w| artifact < w.first || w.last < artifact),
        "the artifact frame is enclosed in nothing: {seqs:?}"
    );
    assert_eq!(seqs.len(), 2);
}

/// **A shared content stream is never edited in place** (scope §3.5): the two pages of
/// `shared-content-stream` get two distinct new streams whose bytes differ, the shared object is
/// gone, each page's tree cites its own ids, and the self-check passed on both — page A binds
/// seven runs, page B six, with the dropped run's operator foreign on B.
#[test]
fn a_shared_content_stream_is_not_edited_in_place() {
    let source = engine_fixture("shared-content-stream");
    let before = lopdf::Document::load_mem(&source).unwrap();
    let pages_before = before.get_pages();
    let shared = before.get_page_contents(pages_before[&1]);
    assert_eq!(
        shared,
        before.get_page_contents(pages_before[&2]),
        "one stream, two pages"
    );
    assert_eq!(shared.len(), 1);

    let written = tag(&source).expect("tags cleanly through the self-check");
    let after = lopdf::Document::load_mem(&written).unwrap();
    let pages = after.get_pages();
    let a = after.get_page_contents(pages[&1]);
    let b = after.get_page_contents(pages[&2]);
    assert_eq!(a.len(), 1);
    assert_eq!(b.len(), 1);
    assert_ne!(a, b, "two streams");
    assert!(
        after.get_object(shared[0]).is_err(),
        "the shared object is gone"
    );
    assert_ne!(
        after.get_page_content(pages[&1]),
        after.get_page_content(pages[&2]),
        "and they differ, because the plans differ"
    );
    assert_eq!(written_sequences(&page_ops(&written, 1)).len(), 2);
    assert_eq!(written_sequences(&page_ops(&written, 2)).len(), 3);

    let t = tree(&written);
    let divs = &t.elements[0].kids;
    assert_eq!(divs.len(), 4, "two blocks per page");
    assert_eq!(divs[0].ids, [0]);
    assert_eq!(divs[1].ids, [1]);
    assert_eq!(
        divs[2].ids,
        [0, 1],
        "page B's block 1 is split around the dropped run"
    );
    assert_eq!(divs[3].ids, [2]);
    assert_eq!(t.next_key, 2);
    assert_eq!(
        t.parent_tree,
        vec![
            (0, vec![("Div".into(), 0), ("Div".into(), 1)]),
            (
                1,
                vec![("Div".into(), 2), ("Div".into(), 2), ("Div".into(), 3)]
            )
        ]
    );

    let artifact = extract(&written);
    let ids = mcids(&artifact);
    assert_eq!(ids.len(), 13, "seven runs on A, six on B");
    assert_eq!(
        ids[2],
        (1, "É".into(), Some(0)),
        "page A reads the seventh run"
    );
    assert_eq!(ids[7], (2, "Water finds its level".into(), Some(0)));
    assert_eq!(ids[8], (2, "and stone keeps its shape".into(), Some(0)));
    assert_eq!(ids[9], (2, "through the long season".into(), Some(1)));
    assert_eq!(ids[10], (2, "Wind moves the grass".into(), Some(2)));
    let detail = &declaration(&artifact, codes::STRUCTURE_TREE_ENGINE_WRITTEN).detail;
    assert!(
        detail.contains("5 of its 5 structure element(s)"),
        "{detail}"
    );
    assert!(detail.contains("13 text run(s)"), "{detail}");
    assert!(
        codes_of(&artifact).contains(&ethos_parser_pdf::limitations::BROKEN_FONT_ENCODING),
        "the dropped run is still declared"
    );
}

// -------------------------------------------------------------------------------------------
// Object numbers, parent-tree keys, and what a rewrite removes
// -------------------------------------------------------------------------------------------

/// An engine fixture loaded with `lopdf`, edited, and saved again.
fn edited(name: &str, edit: impl FnOnce(&mut lopdf::Document)) -> Vec<u8> {
    let mut doc = lopdf::Document::load_mem(&engine_fixture(name)).expect("lopdf loads");
    edit(&mut doc);
    let mut out = Vec::new();
    doc.save_to(&mut out).expect("saves");
    out
}

fn first_page(doc: &lopdf::Document) -> ObjectId {
    doc.get_pages()[&1]
}

fn widget(doc: &lopdf::Document) -> Dictionary {
    doc.objects
        .values()
        .find_map(|o| match o {
            Object::Dictionary(d)
                if d.get(b"Subtype").ok() == Some(&Object::Name(b"Widget".to_vec())) =>
            {
                Some(d.clone())
            }
            _ => None,
        })
        .expect("a widget annotation")
}

/// **No object the writer adds takes a number the source already names.**
/// `form-orphan-widget`'s widget names `/Parent 9 0 R` in a file holding objects 1 to 7, so the
/// numbers `lopdf` allocates next reach 9: the widget's parent became the tree's root, a source
/// object changing what it says with no byte of it rewritten. The self-check refused that
/// output, because a limitation moved; the S4 round trip found it. The writer now numbers every
/// new object above the highest number any reference names, and the reference stays dangling.
#[test]
fn a_dangling_reference_is_not_captured_by_a_written_object() {
    let source = engine_fixture("form-orphan-widget");
    let before = lopdf::Document::load_mem(&source).unwrap();
    let dangling = widget(&before)
        .get(b"Parent")
        .unwrap()
        .as_reference()
        .unwrap();
    assert!(
        before.get_object(dangling).is_err(),
        "the fixture's /Parent names no object"
    );
    assert!(
        dangling.0 > before.max_id,
        "{dangling:?} lies past the highest object, {}",
        before.max_id
    );

    let written = tag(&source).expect("tags cleanly through the self-check");
    let after = lopdf::Document::load_mem(&written).unwrap();
    assert_eq!(
        widget(&after)
            .get(b"Parent")
            .unwrap()
            .as_reference()
            .unwrap(),
        dangling
    );
    assert!(
        after.get_object(dangling).is_err(),
        "nothing the writer added answers the widget's /Parent"
    );
    let added: Vec<ObjectId> = after
        .objects
        .keys()
        .filter(|id| !before.objects.contains_key(id))
        .copied()
        .collect();
    assert!(
        added.len() >= 3,
        "a stream, the root and a /Document at least: {added:?}"
    );
    assert!(added.iter().all(|&(n, _)| n > dangling.0), "{added:?}");
    assert!(
        codes_of(&extract(&written)).contains(&codes::FORM_FIELD_PARENT_UNRESOLVED),
        "the reader still finds the parent unresolved"
    );
}

/// **A dangling reference past the allocation moves no number** (review of `8500ab3`). Numbering
/// every added object above the highest number any reference names wrote a cross-reference table
/// as long as that number: with `/EthosDangling 10000000 0 R` on the catalog, qpdf 12.3.2 read the
/// output's page as blank and Ghostscript 10.06 could not open it, while this engine's reader —
/// and so the self-check — read it correctly. The writer numbers from the highest object the file
/// holds, and raises that floor only past a dangling number its own allocation would reach.
#[test]
fn a_dangling_reference_past_the_allocation_moves_no_number() {
    let source = edited("leading-gap-two-blocks", |doc| {
        let root = doc.trailer.get(b"Root").unwrap().as_reference().unwrap();
        doc.get_dictionary_mut(root)
            .unwrap()
            .set("EthosDangling", Object::Reference((10_000_000, 0)));
    });
    let before = lopdf::Document::load_mem(&source).unwrap();
    let written = tag(&source).expect("tags cleanly through the self-check");
    let after = lopdf::Document::load_mem(&written).unwrap();
    assert_eq!(
        catalog(&after).get(b"EthosDangling").unwrap(),
        &Object::Reference((10_000_000, 0)),
        "the reference is kept as the source wrote it"
    );
    assert!(
        after.get_object((10_000_000, 0)).is_err(),
        "and names nothing"
    );
    let (highest, _) = *after.objects.keys().next_back().unwrap();
    assert!(
        highest <= before.max_id + 8,
        "numbered from the objects the file holds: {highest}, the source's highest {}",
        before.max_id
    );
    assert!(
        after.trailer.get(b"Size").unwrap().as_i64().unwrap() < 100,
        "the cross-reference table stays the document's size"
    );
}

/// **A `/StructParents` or `/StructParent` key without a tree is refused by name**, before
/// anything is read: the key indexes a parent tree the document no longer has, and the tree this
/// writer adds would answer it with elements that do not hold that object's content. Of the 293
/// documents the S4 round trip reaches, no document it tagged carries either key; the 48 that
/// carry one with no tree are all refused already, for the marked-content ids their pages hold.
#[test]
fn a_struct_parent_key_without_a_tree_is_refused_by_name() {
    let refused = |bytes: &[u8]| match tag(bytes) {
        Err(EngineError::Unsupported { what, detail }) if what == "tagging" => detail,
        Ok(written) => panic!("expected a tagging refusal, got {} bytes", written.len()),
        Err(other) => panic!("expected a tagging refusal, got {other}"),
    };

    let on_the_page = edited("leading-gap-two-blocks", |doc| {
        let page = first_page(doc);
        doc.get_dictionary_mut(page)
            .unwrap()
            .set("StructParents", Object::Integer(0));
    });
    let page = first_page(&lopdf::Document::load_mem(&on_the_page).unwrap());
    let detail = refused(&on_the_page);
    assert!(
        detail.starts_with(&format!(
            "object {} {} R carries /StructParents and the catalog declares no /StructTreeRoot",
            page.0, page.1
        )),
        "{detail}"
    );

    let on_an_annotation = edited("leading-gap-two-blocks", |doc| {
        let link = doc.add_object(dictionary! {
            "Type" => "Annot",
            "Subtype" => "Link",
            "Rect" => vec![Object::Integer(0), Object::Integer(0), Object::Integer(10), Object::Integer(10)],
            "StructParent" => Object::Integer(0),
        });
        let page = first_page(doc);
        doc.get_dictionary_mut(page)
            .unwrap()
            .set("Annots", vec![Object::Reference(link)]);
    });
    let detail = refused(&on_an_annotation);
    assert!(
        detail.contains("carries /StructParent and the catalog declares no /StructTreeRoot"),
        "{detail}"
    );

    tag(&edited("leading-gap-two-blocks", |_| {}))
        .expect("the same fixture, saved again without either key, tags");

    // A null value is an absent entry (PDF 32000-1 §7.3.7), so it is no key.
    tag(&edited("leading-gap-two-blocks", |doc| {
        let page = first_page(doc);
        doc.get_dictionary_mut(page)
            .unwrap()
            .set("StructParents", Object::Null);
    }))
    .expect("a null key is no key, and the page tags");
}

/// **A superseded stream is removed only when nothing names it.** Page 1 lists a drawing-only
/// stream before its text, `[G T]`; a second page lists `G` alone and shows no text, so it is not
/// rewritten. Page 1 becomes one new stream; `T` is removed, and `G`, which page 2 still lists,
/// is kept. With `T` also named from the catalog, `T` is kept too: removing a stream some other
/// object names would leave that reference dangling.
#[test]
fn a_superseded_stream_is_removed_only_when_nothing_names_it() {
    let two_pages = |hold_the_text: bool| {
        edited("leading-gap-two-blocks", |doc| {
            let page1 = first_page(doc);
            let dict = doc.get_dictionary(page1).unwrap();
            let text = dict.get(b"Contents").unwrap().as_reference().unwrap();
            let pages = dict.get(b"Parent").unwrap().as_reference().unwrap();
            let drawing =
                doc.add_object(Stream::new(Dictionary::new(), b"0 0 m 10 10 l S".to_vec()));
            doc.get_dictionary_mut(page1).unwrap().set(
                "Contents",
                vec![Object::Reference(drawing), Object::Reference(text)],
            );
            let page2 = doc.add_object(dictionary! {
                "Type" => "Page",
                "Parent" => Object::Reference(pages),
                "MediaBox" => vec![Object::Integer(0), Object::Integer(0), Object::Integer(300), Object::Integer(720)],
                "Contents" => Object::Reference(drawing),
            });
            let kids = doc.get_dictionary_mut(pages).unwrap();
            kids.get_mut(b"Kids")
                .unwrap()
                .as_array_mut()
                .unwrap()
                .push(Object::Reference(page2));
            kids.set("Count", Object::Integer(2));
            if hold_the_text {
                let root = doc.trailer.get(b"Root").unwrap().as_reference().unwrap();
                doc.get_dictionary_mut(root)
                    .unwrap()
                    .set("EthosTestHold", Object::Reference(text));
            }
        })
    };

    let source = two_pages(false);
    let before = lopdf::Document::load_mem(&source).unwrap();
    let listed = before.get_page_contents(first_page(&before));
    let [drawing, text] = listed[..] else {
        panic!("page 1 lists two streams: {listed:?}");
    };
    assert_eq!(before.get_page_contents(before.get_pages()[&2]), [drawing]);

    let written = tag(&source).expect("tags cleanly through the self-check");
    let after = lopdf::Document::load_mem(&written).unwrap();
    let rewritten = after.get_page_contents(first_page(&after));
    assert_eq!(rewritten.len(), 1, "page 1 is one stream");
    assert!(!listed.contains(&rewritten[0]), "a new one");
    assert_eq!(
        after.get_page_contents(after.get_pages()[&2]),
        [drawing],
        "page 2 is not rewritten"
    );
    assert!(
        after.get_object(drawing).is_ok(),
        "the stream page 2 still lists is kept"
    );
    assert!(
        after.get_object(text).is_err(),
        "the stream nothing names is removed"
    );

    let written = tag(&two_pages(true)).expect("tags cleanly through the self-check");
    let after = lopdf::Document::load_mem(&written).unwrap();
    assert_eq!(after.get_page_contents(first_page(&after)).len(), 1);
    assert!(
        after.get_object(text).is_ok(),
        "the catalog still names the text stream, so it is kept"
    );
    assert!(after.get_object(drawing).is_ok());
}

/// **A page whose `/Contents` is an array becomes one stream** (scope §3.5): the text object of
/// `leading-gap-two-blocks` cut in two streams before its fourth line's positioning, `[T1 T2]`.
/// The writer decodes both, splices the joined buffer and emits one stream, which holds the
/// newline that separated them; both originals are removed; and every run reads back bound as on
/// the uncut fixture. The same with the array given by reference, which the review of `8500ab3`
/// found kept, and its streams with it: the array is removed too.
#[test]
fn a_page_whose_contents_is_an_array_becomes_one_stream() {
    for indirect in [false, true] {
        array_contents_become_one_stream(indirect);
    }
}

fn array_contents_become_one_stream(indirect: bool) {
    let mut array_id = None;
    let source = edited("leading-gap-two-blocks", |doc| {
        let page = first_page(doc);
        let whole = doc
            .get_dictionary(page)
            .unwrap()
            .get(b"Contents")
            .unwrap()
            .as_reference()
            .unwrap();
        let bytes = doc
            .get_object(whole)
            .unwrap()
            .as_stream()
            .unwrap()
            .content
            .clone();
        let cut = bytes
            .windows(17)
            .position(|w| w == b"1 0 0 1 72 644 Tm")
            .expect("the fourth line's positioning");
        let first = doc.add_object(Stream::new(Dictionary::new(), bytes[..cut].to_vec()));
        let second = doc.add_object(Stream::new(Dictionary::new(), bytes[cut..].to_vec()));
        let array = Object::Array(vec![Object::Reference(first), Object::Reference(second)]);
        let contents = if indirect {
            let id = doc.add_object(array);
            array_id = Some(id);
            Object::Reference(id)
        } else {
            array
        };
        doc.get_dictionary_mut(page)
            .unwrap()
            .set("Contents", contents);
        doc.objects.remove(&whole);
    });
    let before = lopdf::Document::load_mem(&source).unwrap();
    let listed = before.get_page_contents(first_page(&before));
    assert_eq!(
        listed.len(),
        2,
        "the page lists two streams (indirect: {indirect})"
    );

    let written = tag(&source).expect("tags cleanly through the self-check");
    let after = lopdf::Document::load_mem(&written).unwrap();
    assert_eq!(after.get_page_contents(first_page(&after)).len(), 1);
    assert!(
        listed.iter().all(|&id| after.get_object(id).is_err()),
        "both originals are removed (indirect: {indirect})"
    );
    if let Some(id) = array_id {
        assert!(
            after.get_object(id).is_err(),
            "the array that listed them is removed"
        );
    }
    assert_eq!(
        read(&written).bindings,
        read(&tagged("leading-gap-two-blocks")).bindings,
        "every run reads back bound as on the uncut fixture"
    );
}

/// **An inline image is never enclosed** (scope §3.4, §3.5): on `inline-image-filtered` the
/// image is one operation outside every written sequence, block 1 is two sequences around it,
/// and the image is still counted on the tagged output.
#[test]
fn an_inline_image_is_never_enclosed() {
    let written = tagged("inline-image-filtered");
    let ops = page_ops(&written, 1);
    let image = operator_at(&ops, "BI", None);
    let seqs = written_sequences(&ops);
    assert_eq!(seqs.len(), 3, "{seqs:?}");
    assert!(
        seqs.iter().all(|w| image < w.first || w.last < image),
        "{seqs:?}"
    );
    assert!(
        seqs[0].last < image && image < seqs[1].first,
        "between block 1's two sequences"
    );
    let t = tree(&written);
    assert_eq!(t.elements[0].kids[0].ids, [0, 1]);
    assert_eq!(t.elements[0].kids[1].ids, [2]);
    let a = extract(&written);
    assert_eq!(
        mcids(&a).iter().map(|(_, _, m)| *m).collect::<Vec<_>>(),
        [Some(0), Some(1), Some(1), Some(2), Some(2), Some(2)]
    );
    assert_eq!(
        *declaration(&a, codes::INLINE_IMAGES_NOT_EMITTED),
        ethos_parser_pdf::limitations::inline_images_not_emitted(1)
    );
}

/// **The nested-frames twin walks to its fixture's tree** (acceptance 1, second half): the
/// writer on `leading-gap-nested-frames` produces `engine-tagged-nested-frames`'s tree, reads
/// back identically, and its content stream is that fixture's token for token.
#[test]
fn the_nested_frames_twin_matches_its_fixture() {
    let written = tagged("leading-gap-nested-frames");
    let by_hand = under_this_rule(engine_fixture("engine-tagged-nested-frames"));
    assert_eq!(tree(&written), tree(&by_hand));
    assert_eq!(read(&written), read(&by_hand));
    assert_eq!(page_tokens(&written, 1), page_tokens(&by_hand, 1));
    let t = tree(&written);
    assert_eq!(t.elements[0].kids[0].ids, [0, 1, 2]);
    assert_eq!(t.elements[0].kids[1].ids, [3]);
    let seqs = written_sequences(&page_ops(&written, 1));
    assert_eq!(seqs[0].inside.as_deref(), Some("Span"));
    assert_eq!(seqs[1].inside.as_deref(), Some("OC"));
    assert_eq!(seqs[2].inside, None);
    assert_eq!(seqs[3].inside, None);
}

// -------------------------------------------------------------------------------------------
// What a full rewrite would break, refused by both writers
// -------------------------------------------------------------------------------------------

/// Both writers on one document, each named by the `what` its refusals carry: `tag`, then
/// `overlay` over the document's own extract.
fn both_writers(bytes: &[u8]) -> [(&'static str, Result<Vec<u8>, EngineError>); 2] {
    let doc = open(bytes);
    let profile = Profile::default();
    let overlay = ethos_parser_pdf::extract(&doc, &profile)
        .and_then(|a| ethos_parser_pdf::build_overlay(&doc, &a, &profile));
    [
        ("tagging", write_tags(&doc, &profile)),
        ("overlay", overlay),
    ]
}

/// **A document showing text through a form XObject is refused** (`docs/30-FORM-XOBJECTS-SCOPE.md`
/// §8). The writer marks text by wrapping the page's own text operators, and a form's text is
/// shown by the form's stream; wrapping the page's `Do` would bind every run of the form to one
/// element, whichever blocks the cut put them in.
#[test]
fn a_document_drawing_text_through_a_form_is_refused() {
    let e = tag(&engine_fixture("form-xobject-text-drawn")).expect_err("the form's text");
    assert_eq!(e.code(), "unsupported", "{e}");
    assert!(e.to_string().contains("through a form XObject"), "{e}");
}

/// **A page whose text was all lost is a page the writer cannot tag**, so the document is refused
/// by the rule for a page that was not processed (§3.6): a tree that reaches only some of it.
#[test]
fn a_document_with_a_page_that_kept_no_run_is_refused() {
    let mut doc =
        lopdf::Document::load_mem(&engine_fixture("broken-font-encoding")).expect("loads");
    let first = doc.get_pages()[&1];
    let mut page = doc.get_dictionary(first).expect("a page").clone();
    let pages = page.get(b"Parent").unwrap().as_reference().unwrap();
    let only_lost = b"BT /F1 24 Tf 1 0 0 1 72 40 Tm (\\310\\311\\312) Tj ET".to_vec();
    let content = doc.add_object(lopdf::Stream::new(lopdf::Dictionary::new(), only_lost));
    page.set("Contents", content);
    let second = doc.add_object(page);
    let tree = doc.get_dictionary_mut(pages).expect("the page tree");
    tree.set("Kids", vec![first.into(), second.into()]);
    tree.set("Count", 2);
    let mut bytes = Vec::new();
    doc.save_to(&mut bytes).expect("saves");

    let e = tag(&bytes).expect_err("a tree would reach only some of the document");
    assert_eq!(e.code(), "unsupported", "got {e}");
    assert!(
        e.to_string().contains("page 2 was not processed")
            && e.to_string().contains("broken-font-encoding"),
        "{e}"
    );
}

/// **A document the empty user password opened is refused by both writers, as encrypted.**
/// `lopdf` decrypts such a document at load and removes `/Encrypt`, so a rewrite writes it back
/// in the clear with its permissions gone: `overlay` did, exit 0, and `tag` refused only in its
/// self-check, after two extractions, because a limitation differed.
#[test]
fn a_document_the_empty_user_password_opened_is_refused_by_both_writers() {
    let encrypted = edited("leading-gap-two-blocks", |doc| {
        // The key derivation reads the first `/ID` string, and this fixture's trailer has none.
        let id = Object::String(
            b"0123456789abcdef".to_vec(),
            lopdf::StringFormat::Hexadecimal,
        );
        doc.trailer.set("ID", vec![id.clone(), id]);
        let state = lopdf::EncryptionState::try_from(lopdf::EncryptionVersion::V1 {
            document: doc,
            owner_password: "owner",
            user_password: "",
            permissions: lopdf::Permissions::default(),
        })
        .expect("an RC4-40 encryption state");
        doc.encrypt(&state)
            .expect("encrypts every string and stream");
    });
    assert!(
        open(&encrypted).opened_encrypted(),
        "the control: the empty user password opened it"
    );
    for (writer, result) in both_writers(&encrypted) {
        let e = result.expect_err(writer);
        assert_eq!(e.code(), "encrypted", "{writer}: {e}");
        assert!(
            e.to_string().starts_with(&format!(
                "encrypted source: {writer}: the document is encrypted and opened with the empty \
                 user password, and a rewritten copy would carry neither its encryption nor its \
                 permissions"
            )),
            "{writer}: {e}"
        );
    }
}

/// **A signed document is refused by both writers, naming the signature.** A signature's
/// `/ByteRange` covers offsets in the file it signed, and a full re-serialisation moves every
/// byte: `overlay` exited 0 on the three signed IRS forms of the corpora, and `tag` on an untagged
/// signed file, and no output's signature verified. A null `/ByteRange` is absent (PDF 32000-1
/// §7.3.7) and signs nothing.
#[test]
fn a_signed_document_is_refused_by_both_writers() {
    // The signature as the IRS forms carry theirs, under the catalog's `/Perms /UR3`.
    let with_signature = |byte_range: Object| {
        let mut signature = None;
        let bytes = edited("leading-gap-two-blocks", |doc| {
            let sig = doc.add_object(dictionary! {
                "Type" => "Sig",
                "Filter" => "Adobe.PPKLite",
                "SubFilter" => "adbe.pkcs7.detached",
                "ByteRange" => byte_range,
                "Contents" => Object::String(vec![0; 8], lopdf::StringFormat::Hexadecimal),
            });
            let root = doc.trailer.get(b"Root").unwrap().as_reference().unwrap();
            doc.get_dictionary_mut(root)
                .unwrap()
                .set("Perms", dictionary! { "UR3" => sig });
            signature = Some(sig);
        });
        (bytes, signature.expect("the signature was added"))
    };

    let (signed, (number, generation)) =
        with_signature([0, 100, 200, 300].map(Object::Integer).to_vec().into());
    for (writer, result) in both_writers(&signed) {
        match result {
            Err(EngineError::Unsupported { what, detail }) if what == writer => assert!(
                detail.starts_with(&format!(
                    "object {number} {generation} R carries a digital signature's /ByteRange: the \
                     signature covers the source's bytes"
                )),
                "{writer}: {detail}"
            ),
            Ok(written) => panic!("{writer}: expected a refusal, got {} bytes", written.len()),
            Err(other) => panic!("{writer}: expected a refusal naming the signature, got {other}"),
        }
    }

    let (null, _) = with_signature(Object::Null);
    for (writer, result) in both_writers(&null) {
        result.unwrap_or_else(|e| panic!("{writer}: a null /ByteRange signs nothing: {e}"));
    }
}

/// **A real outside `f32`'s range is refused by both writers, naming where it is.** `lopdf` reads
/// a real spelled out past `f32::MAX` as infinite, and its writer prints the bare token `inf`,
/// which qpdf refuses: `tag` wrote a font descriptor's `/XHeight` so, exit 0, and `overlay` a
/// page's `/PieceInfo` scale, after which Ghostscript found no page. The trailer is written too.
#[test]
fn a_real_outside_f32s_range_is_refused_by_both_writers() {
    // `lopdf` writes a name at `/EthosHuge`, and the name is then overwritten byte for byte by a
    // real past `f32::MAX`, so no offset moves.
    let with_huge_real = |place: fn(&mut lopdf::Document, Object)| {
        let name = "EthosPlaceholder".repeat(3);
        let mut bytes = edited("leading-gap-two-blocks", |doc| {
            place(doc, Object::Name(name.clone().into_bytes()))
        });
        let from = format!("/{name}");
        let to = format!(" 4{}.0", "0".repeat(from.len() - 4));
        let at = bytes
            .windows(from.len())
            .position(|w| w == from.as_bytes())
            .expect("the placeholder is written");
        bytes[at..at + from.len()].copy_from_slice(to.as_bytes());
        bytes
    };
    let on_the_page = with_huge_real(|doc, value| {
        let page = first_page(doc);
        doc.get_dictionary_mut(page)
            .unwrap()
            .set("EthosHuge", value);
    });
    let in_the_trailer = with_huge_real(|doc, value| doc.trailer.set("EthosHuge", value));

    let loaded = lopdf::Document::load_mem(&on_the_page).unwrap();
    let (number, generation) = first_page(&loaded);
    let infinite = Object::Real(f32::INFINITY);
    assert_eq!(
        loaded
            .get_dictionary((number, generation))
            .unwrap()
            .get(b"EthosHuge")
            .unwrap(),
        &infinite,
        "the control: lopdf reads the page's real as infinite"
    );
    let loaded = lopdf::Document::load_mem(&in_the_trailer).unwrap();
    assert_eq!(
        loaded.trailer.get(b"EthosHuge").unwrap(),
        &infinite,
        "and the trailer's"
    );

    for (bytes, place) in [
        (on_the_page, format!("object {number} {generation} R")),
        (in_the_trailer, "the trailer".to_string()),
    ] {
        for (writer, result) in both_writers(&bytes) {
            match result {
                Err(EngineError::Unsupported { what, detail }) if what == writer => assert_eq!(
                    detail,
                    format!(
                        "{place} holds a real outside f32's range, which the writer would print \
                         as `inf`, a token no reader accepts"
                    ),
                    "{writer}"
                ),
                Ok(written) => panic!("{writer}: expected a refusal, got {} bytes", written.len()),
                Err(other) => panic!("{writer}: expected a refusal naming {place}, got {other}"),
            }
        }
    }
}

/// **A real the writer would print past the 64-bit integers is refused by both writers**.
/// `lopdf` prints a real with `Display`, which writes no exponent, so `1e25` is a 26-digit
/// integer token: qpdf read the object holding one as null, and `overlay` had written it, exit 0.
/// A real inside the range prints as an integer qpdf and `lopdf` read, and is written.
#[test]
fn a_real_printed_past_the_64_bit_integers_is_refused_by_both_writers() {
    // A placeholder name exactly as long as the real that overwrites it, so no offset moves.
    let with_real = |token: &str| {
        let name = "E".repeat(token.len() - 1);
        let mut bytes = edited("leading-gap-two-blocks", |doc| {
            let page = first_page(doc);
            doc.get_dictionary_mut(page)
                .unwrap()
                .set("EthosBig", Object::Name(name.clone().into_bytes()));
        });
        let from = format!("/{name}");
        let at = bytes
            .windows(from.len())
            .position(|w| w == from.as_bytes())
            .expect("the placeholder is written");
        bytes[at..at + from.len()].copy_from_slice(token.as_bytes());
        bytes
    };

    let past = with_real(" 10000000000000000000000000.0");
    let loaded = lopdf::Document::load_mem(&past).unwrap();
    let (number, generation) = first_page(&loaded);
    let big = loaded
        .get_dictionary((number, generation))
        .unwrap()
        .get(b"EthosBig")
        .unwrap()
        .as_float()
        .expect("the control: lopdf reads it as a real");
    assert!(big.is_finite() && big > 9.3e18, "{big}");
    for (writer, result) in both_writers(&past) {
        match result {
            Err(EngineError::Unsupported { what, detail }) if what == writer => assert_eq!(
                detail,
                format!(
                    "object {number} {generation} R holds a real the writer would print as the \
                     integer `{big}`, past the 64-bit range qpdf reads an integer into"
                ),
                "{writer}"
            ),
            Ok(written) => panic!("{writer}: expected a refusal, got {} bytes", written.len()),
            Err(other) => panic!("{writer}: expected a refusal, got {other}"),
        }
    }

    // 10^18 is inside the range: written, and read back as the integer it prints as.
    let inside = with_real(" 1000000000000000000.0");
    for (writer, result) in both_writers(&inside) {
        let written = result.unwrap_or_else(|e| panic!("{writer}: {e}"));
        let back = lopdf::Document::load_mem(&written).expect("the output loads");
        let value = back
            .get_dictionary(first_page(&back))
            .unwrap()
            .get(b"EthosBig")
            .unwrap()
            .clone();
        assert_eq!(
            value,
            Object::Integer(1_000_000_000_000_000_000),
            "{writer}"
        );
    }
}

/// **A stream `lopdf` read without its data is refused by both writers**. Data that
/// does not end at `endstream` where `/Length` says it does makes `lopdf` load the object as its
/// bare dictionary, and both writers copied that dictionary alone: Ghostscript's bounding box of
/// `d2_image_length_short.pdf` reaches y = 300 on the source and y = 697 on `tag`'s output.
#[test]
fn a_stream_read_without_its_data_is_refused_by_both_writers() {
    // 1,234 bytes whose `/Length` is overwritten in place, so no offset moves.
    let with_length = |length: &[u8]| {
        let mut bytes = edited("leading-gap-two-blocks", |doc| {
            doc.add_object(Stream::new(
                dictionary! {
                    "Type" => "XObject",
                    "Subtype" => "Image",
                    "Width" => 1234,
                    "Height" => 1,
                    "ColorSpace" => "DeviceGray",
                    "BitsPerComponent" => 8,
                },
                vec![0x7f; 1234],
            ));
        });
        let from = b"/Length 1234";
        let at: Vec<usize> = (0..bytes.len() - from.len())
            .filter(|&i| bytes[i..].starts_with(from))
            .collect();
        assert_eq!(at.len(), 1, "the image's own /Length, once");
        bytes[at[0]..at[0] + from.len()].copy_from_slice(length);
        bytes
    };

    let lost = with_length(b"/Length 1200");
    let loaded = lopdf::Document::load_mem(&lost).expect("lopdf loads it");
    let (number, generation) = loaded
        .objects
        .iter()
        .find(|(_, o)| matches!(o, Object::Dictionary(d) if d.has_type(b"XObject")))
        .map(|(id, _)| *id)
        .expect("the control: lopdf holds the image as its bare dictionary");
    for (writer, result) in both_writers(&lost) {
        match result {
            Err(EngineError::Unsupported { what, detail }) if what == writer => assert_eq!(
                detail,
                format!(
                    "object {number} {generation} R is written as a stream and was read as its \
                     bare dictionary, without its data: its /Length does not end at \
                     `endstream`, or its `stream` keyword is malformed, and a rewritten copy \
                     would carry the dictionary alone"
                ),
                "{writer}"
            ),
            Ok(written) => panic!("{writer}: expected a refusal, got {} bytes", written.len()),
            Err(other) => panic!("{writer}: expected a refusal, got {other}"),
        }
    }

    // The same bytes under the right `/Length` are a stream, and are written.
    for (writer, result) in both_writers(&with_length(b"/Length 1234")) {
        result.unwrap_or_else(|e| panic!("{writer}: {e}"));
    }
}

/// **Object numbers far past the object count are refused by both writers** (review
/// 2026-09-26). `lopdf`'s writer walks every number below the highest, which one object sets: five
/// objects, one numbered 1,000,000,000, kept `overlay` busy 2.2 s. One object numbered 100,000
/// here is past the ceiling and still quick to write without it.
#[test]
fn object_numbers_far_past_the_object_count_are_refused_by_both_writers() {
    let bytes = edited("leading-gap-two-blocks", |doc| {
        doc.objects.insert((100_000, 0), Object::Null);
        doc.max_id = 100_000;
    });
    let objects = lopdf::Document::load_mem(&bytes)
        .expect("the control: lopdf loads it")
        .objects
        .len();
    for (writer, result) in both_writers(&bytes) {
        match result {
            Err(EngineError::ResourceLimit { limit, configured }) => {
                assert_eq!(
                    limit,
                    format!("{writer}: object numbers reaching 100000 for {objects} object(s)")
                );
                assert_eq!(configured, (objects * 16 + 1024).to_string(), "{writer}");
            }
            Ok(written) => panic!("{writer}: expected a refusal, got {} bytes", written.len()),
            Err(other) => panic!("{writer}: expected a resource limit, got {other}"),
        }
    }
}
