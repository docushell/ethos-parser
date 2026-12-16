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

//! `ethos-parser mcp` — the first adapter, driven the way a host drives it (v1.2-S1).
//!
//! # What this suite exists to establish
//!
//! The version gate is not "the protocol works". It is **the handle law**, from
//! `docs/history/12-V12-SCOPE.md` §3 and memo §16.7: the engine mints every locator, hands it back as an
//! opaque handle, and re-validates it on the way in — and a handle it did not mint **fails
//! closed**.
//!
//! [`a_minted_handle_round_trips_and_a_forged_one_fails_closed`] is that sentence as an
//! executable, run against the real binary over a real pipe.
//!
//! The other half is that an artifact does not change by travelling through an adapter:
//! [`the_artifact_through_mcp_is_the_artifact_the_cli_prints`] compares the bytes.

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use serde_json::{json, Value};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("repo root")
        .to_path_buf()
}

/// The conformance corpus, resolved through `fixtures/manifest.json`.
///
/// **The manifest declares the root and the `ETHOS_FIXTURES` override; this harness used to
/// hardcode `../ethos/fixtures` and ignore both** (v2-S10.2). That made it green only where the
/// corpus happens to be a sibling checkout of this one — and CI is not such a place: the workflow
/// checks the verifier out at `ethos-oracle/` and points `ETHOS_FIXTURES` there, so every
/// `conformance` call here resolved to a path that does not exist. `classify_cli.rs`,
/// `diagnostics.rs`, `grounding.rs` and `library_surface.rs` have always read the declaration.
fn conformance(rel: &str) -> PathBuf {
    let m: Value = serde_json::from_slice(
        &std::fs::read(repo_root().join("fixtures/manifest.json")).expect("manifest"),
    )
    .expect("valid JSON");
    let decl = &m["roots"]["conformance"];
    let root = match decl["env"].as_str().and_then(|e| std::env::var(e).ok()) {
        Some(v) => PathBuf::from(v),
        None => repo_root().join(decl["default"].as_str().expect("default")),
    };
    let p = root.join(rel);
    assert!(p.is_file(), "fixture missing: {}", p.display());
    p
}

/// Speak a session to `ethos-parser mcp` over a real pipe and collect one response per line.
///
/// A spawned process rather than a call into the module: the thing under test is what a host gets,
/// and a host gets a subprocess reading stdin.
fn session(requests: &[Value]) -> Vec<Value> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_ethos-parser"))
        .arg("mcp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the engine binary runs");

    {
        let stdin = child.stdin.as_mut().expect("stdin");
        for r in requests {
            writeln!(stdin, "{r}").expect("write request");
        }
    }

    let out = child.wait_with_output().expect("the server exits");
    assert_eq!(
        out.status.code(),
        Some(0),
        "the server must close cleanly: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).expect("one JSON-RPC response per line"))
        .collect()
}

fn call(name: &str, arguments: Value, id: u64) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": "tools/call",
        "params": { "name": name, "arguments": arguments }
    })
}

/// The representation `ethos-parser extract` prints, as parsed JSON.
fn cli_extract(pdf: &std::path::Path) -> (Vec<u8>, Value) {
    let out = Command::new(env!("CARGO_BIN_EXE_ethos-parser"))
        .args(["extract", pdf.to_str().unwrap()])
        .output()
        .expect("engine extract runs");
    assert_eq!(out.status.code(), Some(0), "extract must succeed");
    let bytes = out
        .stdout
        .strip_suffix(b"\n")
        .unwrap_or(&out.stdout)
        .to_vec();
    let value = serde_json::from_slice(&bytes).expect("canonical JSON");
    (bytes, value)
}

// -------------------------------------------------------------------------------------------
// The protocol
// -------------------------------------------------------------------------------------------

/// A host's opening exchange: initialize, the notification that takes no reply, tools/list.
#[test]
fn the_server_completes_a_hosts_opening_handshake() {
    let responses = session(&[
        json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {} }),
        // No `id`. Answering it would be a protocol error, so the response count below is the
        // assertion that it was not answered.
        json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
        json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list", "params": {} }),
        json!({ "jsonrpc": "2.0", "id": 3, "method": "ping", "params": {} }),
    ]);

    assert_eq!(
        responses.len(),
        3,
        "three requests carried an id; the notification must not be answered: {responses:?}"
    );

    let init = &responses[0]["result"];
    assert!(init["protocolVersion"].is_string());
    assert_eq!(init["serverInfo"]["name"], "ethos-parser");
    assert!(
        init["capabilities"]["tools"].is_object(),
        "tools is the only capability this server claims"
    );

    let names: Vec<&str> = responses[1]["result"]["tools"]
        .as_array()
        .expect("tools")
        .iter()
        .map(|t| t["name"].as_str().expect("a name"))
        .collect();
    assert_eq!(
        names,
        vec!["extract", "ground", "node_get", "locate", "markdown"]
    );
}

/// **No tool argument names a coordinate**, read off the wire rather than off the source.
///
/// The corollary of the handle law (`docs/history/12-V12-SCOPE.md` §3): a tool that grew a `bbox` argument
/// would let the model author a locator the engine then trusts, and no wording in a description
/// would stop it. The unit test in `mcp.rs` checks the table; this one checks what a host is
/// actually told.
#[test]
fn no_advertised_tool_argument_lets_the_model_author_a_locator() {
    let responses =
        session(&[json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list", "params": {} })]);
    let tools = responses[0]["result"]["tools"].as_array().expect("tools");
    assert!(!tools.is_empty(), "an empty list would pass vacuously");

    for tool in tools {
        let props = tool["inputSchema"]["properties"]
            .as_object()
            .expect("every tool declares its properties");
        for name in props.keys() {
            for banned in [
                "page", "bbox", "box", "rect", "x", "y", "w", "h", "width", "height", "row",
                "column", "col", "span", "region", "coords", "offset",
            ] {
                assert_ne!(
                    name.as_str(),
                    banned,
                    "tool `{}` advertises `{banned}`, which is a locator the model can compose",
                    tool["name"]
                );
            }
        }
        assert_eq!(
            tool["inputSchema"]["additionalProperties"],
            json!(false),
            "tool `{}` accepts extra arguments, which is where a locator sneaks in",
            tool["name"]
        );
    }
}

// -------------------------------------------------------------------------------------------
// The artifact
// -------------------------------------------------------------------------------------------

/// **An artifact does not change by travelling through an adapter.**
///
/// `structuredContent` is the canonical artifact, and it is compared against what `ethos-parser extract`
/// prints. A summary the model reads is a separate field, and it carries no locator.
#[test]
fn the_artifact_through_mcp_is_the_artifact_the_cli_prints() {
    let pdf = conformance("synthetic/simple-text/document.pdf");
    let (cli_bytes, cli_value) = cli_extract(&pdf);

    let responses = session(&[call("extract", json!({ "path": pdf.to_str().unwrap() }), 1)]);
    let result = &responses[0]["result"];
    assert_eq!(result["isError"], json!(false));
    assert_eq!(
        result["structuredContent"], cli_value,
        "the adapter must return the artifact, not a re-serialization of it"
    );

    // And re-canonicalizing what came back reproduces the CLI's bytes exactly — the check that
    // would catch a field reordered or an integer widened on the way through.
    let round_tripped = ethos_parser_core::c14n_bytes(&result["structuredContent"])
        .expect("the returned artifact canonicalizes");
    assert_eq!(
        round_tripped, cli_bytes,
        "byte identity across the adapter, not merely structural equality"
    );

    // **The summary is counts, and nothing a pipeline would bind to.**
    let content = result["content"][0]["text"].as_str().expect("a summary");
    for locator in ["bbox", "[", "x0", "origin", "sha256:", "s1"] {
        assert!(
            !content.contains(locator),
            "`{locator}` reached the model-facing summary: {content:?}"
        );
    }
}

/// **An argument a tool's schema does not declare is refused** (review 2026-09-26). Every tool
/// advertises `additionalProperties: false`, and the server read the keys it knew and dropped the
/// rest: `extract` with `max_pages: 1` processed every page, so a host that believed it had
/// bounded the call had not.
#[test]
fn an_argument_a_tools_schema_does_not_declare_is_refused() {
    let pdf = conformance("synthetic/simple-text/document.pdf");
    let path = pdf.to_str().unwrap();
    let responses = session(&[
        call("extract", json!({ "path": path }), 1),
        call("extract", json!({ "path": path, "max_pages": 1 }), 2),
        call(
            "node_get",
            json!({ "representation": {}, "node_id": "s1", "page": 1 }),
            3,
        ),
    ]);
    assert_eq!(
        responses[0]["result"]["isError"],
        json!(false),
        "the declared arguments alone read"
    );
    for (response, key) in [(&responses[1], "max_pages"), (&responses[2], "page")] {
        assert_eq!(response["error"]["code"], json!(-32602), "{response}");
        assert!(
            response["error"]["message"]
                .as_str()
                .is_some_and(|m| m.contains(&format!("takes no argument `{key}`"))),
            "{response}"
        );
    }
}

/// A DOCX over MCP reads through the same router the CLI uses (0.38.0). Before
/// the router was shared, `mcp extract` called the PDF reader directly and a
/// DOCX was refused for lacking a `%PDF-` header — the wrong-cause refusal
/// v2-S6, v2-S8, and v2-S10 each retired for a format on the CLI surface while
/// the MCP surface silently kept it.
#[test]
fn an_office_document_through_mcp_gets_the_office_reader() {
    let docx = repo_root().join("fixtures/office/simple-paragraphs/document.docx");
    let responses = session(&[call(
        "extract",
        json!({ "path": docx.to_str().unwrap() }),
        1,
    )]);
    let result = &responses[0]["result"];
    assert_eq!(result["isError"], json!(false), "{result}");
    assert_eq!(
        result["structuredContent"]["representation"]["source"]["media_type"],
        json!("application/vnd.openxmlformats-officedocument.wordprocessingml.document"),
        "the office reader answered, under its own media type"
    );
}

/// Bytes that state no format get the router's own refusal over MCP — naming
/// what was looked for, never a missing `%PDF-` header they never aimed at.
#[test]
fn no_format_bytes_through_mcp_get_the_routers_refusal() {
    let dir = std::env::temp_dir().join(format!(
        "engine-mcp-no-format-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock after epoch")
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let path = dir.join("notes.csv");
    std::fs::write(&path, b"a,b,c\n1,2,3\n").expect("temp file");

    let responses = session(&[call(
        "extract",
        json!({ "path": path.to_str().unwrap() }),
        1,
    )]);
    let result = &responses[0]["result"];
    assert_eq!(result["isError"], json!(true));
    let message = result["content"][0]["text"].as_str().expect("a refusal");
    assert!(
        message.contains("state no format this engine reads"),
        "the refusal names its cause: {message}"
    );
    assert!(
        !message.contains("%PDF-"),
        "a file that never aimed at the PDF reader must not be refused for missing its header: {message}"
    );
}

// -------------------------------------------------------------------------------------------
// The handle law — the version gate
// -------------------------------------------------------------------------------------------

/// **Mint, opaque, re-validate — and a handle this engine did not mint fails closed.**
///
/// The sentence memo §16.7 says decides whether MCP is the best host or the worst, run against the
/// real binary:
///
/// | handed to `node_get` | expected |
/// | --- | --- |
/// | a node id the engine minted, copied from the artifact | the node record |
/// | an id nothing minted | **error**, not an empty result |
/// | a representation whose text was edited on the way through | **error**, at the fingerprint |
///
/// The third row is the one a prompt could never enforce: a model that rewrites the artifact it
/// was handed does not get an answer about a document that never existed.
#[test]
fn a_minted_handle_round_trips_and_a_forged_one_fails_closed() {
    let pdf = conformance("synthetic/simple-text/document.pdf");
    let (_, repr) = cli_extract(&pdf);

    // The id is READ OFF the artifact rather than hardcoded. A hardcoded id that stopped existing
    // would make the forged-id half pass for the wrong reason.
    let minted = repr["representation"]["nodes"][0]["id"]
        .as_str()
        .expect("extract minted at least one node")
        .to_string();

    let mut tampered = repr.clone();
    tampered["representation"]["nodes"][0]["text"] = json!("Tampered");

    let responses = session(&[
        call(
            "node_get",
            json!({ "representation": repr, "node_id": minted }),
            1,
        ),
        call(
            "node_get",
            json!({ "representation": repr, "node_id": "s-forged" }),
            2,
        ),
        call(
            "node_get",
            json!({ "representation": tampered, "node_id": minted }),
            3,
        ),
    ]);

    // 1. The minted handle returns the node from THAT artifact.
    let ok = &responses[0]["result"];
    assert_eq!(ok["isError"], json!(false), "{ok:?}");
    assert_eq!(ok["structuredContent"]["id"], json!(minted));
    assert_eq!(
        ok["structuredContent"], repr["representation"]["nodes"][0],
        "the node record must be the one the artifact carries, verbatim"
    );

    // 2. A forged handle is an ERROR, not an empty result. An empty result would tell the model
    //    its guess was merely unlucky.
    let forged = &responses[1]["result"];
    assert_eq!(
        forged["isError"],
        json!(true),
        "a forged handle must fail closed: {forged:?}"
    );
    assert!(
        forged.get("structuredContent").is_none(),
        "a refusal carries no artifact, or the refusal is decorative"
    );
    let message = forged["content"][0]["text"].as_str().unwrap_or("");
    assert!(
        message.contains("s-forged") && message.contains("not a node"),
        "the refusal must name what was refused: {message:?}"
    );

    // 3. An edited representation fails at the fingerprint, before any lookup happens.
    let tampered = &responses[2]["result"];
    assert_eq!(
        tampered["isError"],
        json!(true),
        "a representation that does not hash to its own digest is not a record this engine speaks \
         for: {tampered:?}"
    );
}

/// `ground` takes the artifact back inline and re-validates it the same way. The path form has its
/// own test, `ground_and_node_get_take_a_path_and_refuse_a_tampered_one`.
#[test]
fn ground_accepts_the_minted_artifact_and_checks_it() {
    let pdf = conformance("synthetic/two-lines/document.pdf");
    let (_, repr) = cli_extract(&pdf);

    let responses = session(&[
        call("ground", json!({ "representation": repr }), 1),
        call("ground", json!({ "representation": { "nope": true } }), 2),
    ]);

    let ok = &responses[0]["result"];
    assert_eq!(ok["isError"], json!(false), "{ok:?}");
    assert_eq!(
        ok["structuredContent"]["artifact_type"], "ethos.grounding.v1",
        "the projection is the one `ethos-parser ground` emits"
    );

    assert_eq!(
        responses[1]["result"]["isError"],
        json!(true),
        "a thing that is not a representation is refused rather than coerced"
    );
}

/// **T14 — `locate` over MCP is the artifact the CLI prints, and its summary carries no locator.**
///
/// The same pattern `the_artifact_through_mcp_is_the_artifact_the_cli_prints` uses, on the fourth
/// tool: re-canonicalizing what came back must reproduce the CLI's stdout byte for byte, which is
/// what would catch a field reordered or an integer widened on the way through.
///
/// **And the not-found reply is not an error reply.** A tool whose error channel answered
/// *whether* a string is present would be a verdict in one composition, which is decision #30's
/// own re-refusal condition. So the second call asserts `isError: false` on a quote the document
/// does not contain, and that the phrase "not found" is nowhere in the summary.
#[test]
fn locate_through_mcp_is_the_artifact_the_cli_prints() {
    let dir = stdio_scratch("locate");
    let (p, _, repr) = extracted_to(&dir);
    let quote = dir.join("q.txt");
    std::fs::write(&quote, b"Measured").expect("write");

    let cli = Command::new(env!("CARGO_BIN_EXE_ethos-parser"))
        .args([
            "locate",
            p.to_str().expect("utf-8"),
            "--quote-file",
            quote.to_str().expect("utf-8"),
        ])
        .output()
        .expect("the CLI runs");
    assert_eq!(
        cli.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&cli.stderr)
    );
    let cli_value: Value = serde_json::from_slice(&cli.stdout).expect("canonical JSON");
    let cli_bytes = cli
        .stdout
        .strip_suffix(b"\n")
        .expect("one newline")
        .to_vec();

    let responses = session(&[
        call(
            "locate",
            json!({ "representation": repr, "quote": "Measured" }),
            1,
        ),
        call(
            "locate",
            json!({ "representation": repr, "quote": "Absent" }),
            2,
        ),
    ]);

    let found = &responses[0]["result"];
    assert_eq!(found["isError"], json!(false), "{found:?}");
    assert_eq!(
        found["structuredContent"], cli_value,
        "the adapter must return the artifact, not a re-serialization of it"
    );
    assert_eq!(
        ethos_parser_core::c14n_bytes(&found["structuredContent"]).expect("canonicalizes"),
        cli_bytes,
        "byte identity across the adapter, not merely structural equality"
    );

    // **The summary is counts, and nothing a pipeline would bind to.**
    let summary = found["content"][0]["text"].as_str().expect("a summary");
    for locator in ["bbox", "[", "x0", "origin", "sha256:", "s1"] {
        assert!(
            !summary.contains(locator),
            "`{locator}` reached the model-facing summary: {summary:?}"
        );
    }
    assert!(
        summary.contains("1 occurrence(s)"),
        "the count is what the model is told: {summary:?}"
    );

    // The empty answer, which is an answer.
    let absent = &responses[1]["result"];
    assert_eq!(
        absent["isError"],
        json!(false),
        "a string that occurs nowhere is not an error: {absent:?}"
    );
    assert_eq!(
        absent["structuredContent"]["occurrences"],
        json!([]),
        "an empty list, and the same artifact shape"
    );
    let summary = absent["content"][0]["text"].as_str().expect("a summary");
    assert!(
        summary.contains("0 occurrence(s)"),
        "the count says it: {summary:?}"
    );
    assert!(
        !summary.to_lowercase().contains("not found"),
        "`not found` is a verdict in two words: {summary:?}"
    );

    // **T7's MCP third** — and the contrast that makes the assertion above mean something. The
    // empty quote *is* an error here, so `isError` distinguishes a refusal from an answer rather
    // than distinguishing found from not found.
    let refused = session(&[call(
        "locate",
        json!({ "representation": repr, "quote": "" }),
        3,
    )]);
    let refused = &refused[0]["result"];
    assert_eq!(refused["isError"], json!(true), "{refused:?}");
    assert!(
        refused["content"][0]["text"]
            .as_str()
            .unwrap_or_default()
            .contains("the quote is empty"),
        "the refusal names the empty quote: {refused:?}"
    );
}

/// **T16's MCP third** — an edited representation is refused by `locate` before a scalar is
/// compared, and the refusal is a tool failure rather than a protocol failure.
#[test]
fn locate_refuses_a_representation_that_does_not_hash_to_its_digest() {
    let dir = stdio_scratch("locate-tampered");
    let (p, bytes, _) = extracted_to(&dir);
    let edited = dir.join("edited.json");
    std::fs::write(&edited, tampered_bytes(&bytes)).expect("write");
    assert!(p.is_file(), "the good copy is beside it");

    let responses = session(&[call(
        "locate",
        json!({ "representation": edited, "quote": "Measured" }),
        1,
    )]);
    let result = &responses[0]["result"];
    assert_eq!(result["isError"], json!(true), "{result:?}");
    assert!(
        result.get("structuredContent").is_none(),
        "no artifact travels with a refusal: {result:?}"
    );
    let message = result["content"][0]["text"].as_str().expect("a message");
    assert!(
        message.contains("representation_c14n_sha256"),
        "the refusal names the digest that disagreed: {message:?}"
    );
}

/// **`markdown` hands a host the text `ethos-parser markdown` prints, and no artifact**
/// (decision #36). Checked against the binary's own output, because what a host gets is what is
/// under test; the summary has to say what the text leaves out, which on this fixture is the value
/// filled in beside its label.
#[test]
fn markdown_through_mcp_is_the_text_the_cli_prints() {
    let pdf = repo_root().join("fixtures/engine/form-field-value/document.pdf");
    let pdf = pdf.to_str().expect("utf-8");
    let out = Command::new(env!("CARGO_BIN_EXE_ethos-parser"))
        .args(["markdown", "--source", pdf])
        .output()
        .expect("engine markdown runs");
    assert_eq!(out.status.code(), Some(0), "markdown must succeed");
    let cli: Value = serde_json::from_slice(&out.stdout).expect("canonical JSON");

    let responses = session(&[call("markdown", json!({ "path": pdf }), 1)]);
    let result = &responses[0]["result"];
    assert_eq!(result["isError"], json!(false), "{result}");
    assert!(
        result.get("structuredContent").is_none(),
        "no artifact reaches the host: {result}"
    );
    let content = result["content"].as_array().expect("content");
    assert_eq!(content.len(), 2, "a summary, then the text: {result}");
    assert_eq!(
        content[1]["text"], cli["markdown"],
        "the CLI's text, unchanged"
    );
    assert!(
        content[0]["text"]
            .as_str()
            .expect("summary")
            .contains("form-field-values-not-projected-v1"),
        "the summary names what the text leaves out: {result}"
    );
}

/// **`drop_hidden` hands a host the text `ethos-parser markdown --drop-hidden` prints, and the
/// summary says it either way** (decision #206, which amends #36). Without the argument the host
/// reads the flagged run and the summary counts it by name; with it the text is the CLI's with the
/// flag and the summary names the bucket and its characters; a value that is no boolean is refused
/// rather than read as `false`, since a host told the text was left out must not get it.
#[test]
fn markdown_through_mcp_drops_flagged_text_as_the_cli_does() {
    let pdf = repo_root().join("fixtures/engine/invisible-render-mode/document.pdf");
    let pdf = pdf.to_str().expect("utf-8");
    let cli = |flags: &[&str]| -> Value {
        let out = Command::new(env!("CARGO_BIN_EXE_ethos-parser"))
            .arg("markdown")
            .args(flags)
            .args(["--source", pdf])
            .output()
            .expect("engine markdown runs");
        assert_eq!(out.status.code(), Some(0), "markdown must succeed");
        serde_json::from_slice(&out.stdout).expect("canonical JSON")
    };
    let (kept, dropped) = (cli(&[]), cli(&["--drop-hidden"]));
    assert_ne!(
        kept["markdown"], dropped["markdown"],
        "the fixture hides a line"
    );

    let responses = session(&[
        call("markdown", json!({ "path": pdf }), 1),
        call("markdown", json!({ "path": pdf, "drop_hidden": false }), 2),
        call("markdown", json!({ "path": pdf, "drop_hidden": true }), 3),
        // No such file: the value is refused before the path is read.
        call(
            "markdown",
            json!({ "path": "/nonexistent.pdf", "drop_hidden": "yes" }),
            4,
        ),
        call("markdown", json!({ "path": pdf, "drop_hidden": null }), 5),
    ]);
    let view = |i: usize| {
        let result = &responses[i]["result"];
        assert_eq!(result["isError"], json!(false), "{result}");
        let content = result["content"].as_array().expect("content");
        assert_eq!(content.len(), 2, "a summary, then the text: {result}");
        (
            content[0]["text"].as_str().expect("summary").to_owned(),
            content[1]["text"].clone(),
        )
    };

    let (summary, text) = view(0);
    assert_eq!(text, kept["markdown"], "the CLI's text, unchanged");
    assert!(
        summary.contains(" flagged-runs-written-v1: 1."),
        "{summary}"
    );
    assert_eq!(view(1), (summary, text), "`false` is the default");

    let (summary, text) = view(2);
    assert_eq!(text, dropped["markdown"], "the CLI's text with the flag");
    assert!(
        summary.contains(" flagged-text-not-projected-v1: 18 character(s) in 1 node(s)."),
        "{summary}"
    );
    assert!(!summary.contains("flagged-runs-written-v1"), "{summary}");

    for refused in [3, 4] {
        let result = &responses[refused]["result"];
        assert_eq!(result["isError"], json!(true), "{result}");
        assert!(
            result["content"][0]["text"]
                .as_str()
                .expect("message")
                .contains("`drop_hidden` must be a boolean"),
            "{result}"
        );
    }
}

/// The relay boundary holds: no tool here emits a verdict, and `verify` is not among them.
///
/// `docs/07-VERIFY-BOUNDARY.md` — the engine invokes a verifier, it does not verify. Wrapping the
/// relay in a second protocol would be a second place for a verdict to be re-derived, so this
/// slice ships no `verify` tool at all.
#[test]
fn no_tool_emits_a_verdict_and_there_is_no_verify_tool() {
    let responses =
        session(&[json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list", "params": {} })]);
    let tools = responses[0]["result"]["tools"].as_array().expect("tools");

    assert!(
        !tools.iter().any(|t| t["name"] == "verify"),
        "a `verify` tool would put a relay behind a second protocol"
    );

    let advertised = serde_json::to_string(&responses[0]["result"]).expect("serializes");
    for word in [
        "grounded",
        "evidence_tier",
        "verdict",
        "confidence",
        "trust_score",
    ] {
        assert!(
            !advertised.contains(word),
            "`{word}` appears in the advertised surface"
        );
    }
}

// -------------------------------------------------------------------------------------------
// The verification ledger, against the real binary
// -------------------------------------------------------------------------------------------

/// A representation this repository owns, extracted by the CLI to a file: the bytes a host would
/// pass back by path, trailing newline included.
fn extracted_to(dir: &std::path::Path) -> (PathBuf, Vec<u8>, Value) {
    let pdf = repo_root().join("fixtures/engine/measured-ink-box/document.pdf");
    let out = Command::new(env!("CARGO_BIN_EXE_ethos-parser"))
        .args(["extract", pdf.to_str().expect("utf-8")])
        .output()
        .expect("extract runs");
    assert_eq!(out.status.code(), Some(0));
    let path = dir.join("a.json");
    std::fs::write(&path, &out.stdout).expect("write");
    let value = serde_json::from_slice(&out.stdout).expect("json");
    (path, out.stdout, value)
}

/// The same length, the declared fingerprint kept, one letter of the node's text flipped.
fn tampered_bytes(bytes: &[u8]) -> Vec<u8> {
    let at = bytes
        .windows(8)
        .rposition(|w| w == b"\"text\":\"")
        .expect("a text field")
        + 8;
    let mut out = bytes.to_vec();
    assert!(out[at].is_ascii_alphabetic());
    out[at] ^= 0x20;
    out
}

/// A directory of its own per test, removed when the test ends, including when it panics.
struct StdioScratch(PathBuf);

impl std::ops::Deref for StdioScratch {
    type Target = std::path::Path;
    fn deref(&self) -> &std::path::Path {
        &self.0
    }
}

impl Drop for StdioScratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn stdio_scratch(name: &str) -> StdioScratch {
    let dir = std::env::temp_dir().join(format!("ethos-mcp-stdio-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch");
    StdioScratch(dir)
}

/// One request to a server of its own, as the raw reply line.
fn one_shot(request: &Value) -> String {
    let mut child = Command::new(env!("CARGO_BIN_EXE_ethos-parser"))
        .arg("mcp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("runs");
    writeln!(child.stdin.take().expect("stdin"), "{request}").expect("write");
    let out = child.wait_with_output().expect("exits");
    assert_eq!(
        out.status.code(),
        Some(0),
        "the server must close cleanly: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout)
        .expect("utf-8")
        .trim_end()
        .to_string()
}

/// **Path form, one process per call: read it, answer from it, refuse its edit.**
///
/// The failure this catches: a path route that trusts bytes it has not verified because they came from a file this
/// engine could have written. Path-form input had no stdio coverage before the ledger existed.
#[test]
fn ground_and_node_get_take_a_path_and_refuse_a_tampered_one() {
    let dir = stdio_scratch("path");
    let (p, bytes, repr) = extracted_to(&dir);
    let minted = repr["representation"]["nodes"][0]["id"]
        .as_str()
        .expect("id")
        .to_string();

    let by_path: Value = serde_json::from_str(&one_shot(&call(
        "ground",
        json!({ "representation": p }),
        1,
    )))
    .expect("json");
    let inline: Value = serde_json::from_str(&one_shot(&call(
        "ground",
        json!({ "representation": repr }),
        1,
    )))
    .expect("json");
    assert_eq!(by_path["result"]["isError"], json!(false), "{by_path}");
    assert_eq!(
        by_path["result"]["structuredContent"],
        inline["result"]["structuredContent"]
    );

    let node: Value = serde_json::from_str(&one_shot(&call(
        "node_get",
        json!({ "representation": p, "node_id": minted }),
        1,
    )))
    .expect("json");
    assert_eq!(
        node["result"]["structuredContent"],
        repr["representation"]["nodes"][0]
    );

    let t = dir.join("t.json");
    std::fs::write(&t, tampered_bytes(&bytes)).expect("write");
    let refused: Value = serde_json::from_str(&one_shot(&call(
        "node_get",
        json!({ "representation": t, "node_id": minted }),
        1,
    )))
    .expect("json");
    assert_eq!(refused["result"]["isError"], json!(true));
    assert!(refused["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or("")
        .contains("declared representation_c14n_sha256"));
}

/// **Every reply in one long session is the reply a fresh server gives at the same file state.**
///
/// One server takes a script of calls with file edits between them — including a same-length
/// rewrite with its mtime put back — and every raw reply line is compared with a server started for
/// that one request. The failure this catches: wiring in the shipped binary that tests of the module cannot see; any
/// answer that depends on an earlier call; a remembered refusal; and a key that is not the bytes.
#[test]
fn every_reply_in_a_session_is_the_reply_a_fresh_server_gives() {
    use std::io::{BufRead, BufReader};

    let dir = stdio_scratch("session");
    let (p, good, repr) = extracted_to(&dir);
    let minted = repr["representation"]["nodes"][0]["id"]
        .as_str()
        .expect("id")
        .to_string();
    let with_newline = dir.join("q.json");
    let mut q = good.clone();
    q.push(b'\n');
    std::fs::write(&with_newline, &q).expect("write");
    let pdf = repo_root().join("fixtures/engine/measured-ink-box/document.pdf");

    enum Step {
        Ask(Value),
        Tamper,
        Restore,
    }
    let node = |path: &std::path::Path, id: &str| {
        call(
            "node_get",
            json!({ "representation": path, "node_id": id }),
            9,
        )
    };
    let mut script = vec![
        Step::Ask(json!({ "jsonrpc": "2.0", "id": 0, "method": "initialize", "params": {} })),
        Step::Ask(call("ground", json!({ "representation": p }), 1)),
        Step::Ask(node(&p, &minted)),
        Step::Ask(node(&p, "s-forged")),
        Step::Tamper,
        Step::Ask(node(&p, &minted)),
        Step::Restore,
        Step::Ask(node(&p, &minted)),
        Step::Ask(call(
            "node_get",
            json!({ "representation": repr, "node_id": minted }),
            3,
        )),
        Step::Ask(call("extract", json!({ "path": pdf }), 4)),
        // The fourth tool, in the same script: its answer must not depend on the calls before it
        // either. `measured-ink-box`'s one run is the text `Measured`.
        Step::Ask(call(
            "locate",
            json!({ "representation": p, "quote": "Measured" }),
            6,
        )),
        Step::Ask(call(
            "locate",
            json!({ "representation": p, "quote": "Absent" }),
            7,
        )),
        Step::Ask(node(&with_newline, &minted)),
        Step::Ask(call("ground", json!({ "representation": p }), 5)),
    ];
    #[cfg(unix)]
    {
        let link = dir.join("link.json");
        std::os::unix::fs::symlink(&p, &link).expect("symlink");
        script.push(Step::Ask(node(&link, &minted)));
    }

    let mut child = Command::new(env!("CARGO_BIN_EXE_ethos-parser"))
        .arg("mcp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("runs");
    let mut stdin = child.stdin.take().expect("stdin");
    let mut stdout = BufReader::new(child.stdout.take().expect("stdout"));
    let mut asked = 0;
    for step in &script {
        match step {
            Step::Tamper => {
                let before = std::fs::metadata(&p).expect("meta");
                let mut f = std::fs::OpenOptions::new()
                    .write(true)
                    .open(&p)
                    .expect("open");
                f.write_all(&tampered_bytes(&good))
                    .expect("rewrite in place");
                f.set_modified(before.modified().expect("mtime"))
                    .expect("restore mtime");
                drop(f);
                let after = std::fs::metadata(&p).expect("meta");
                assert_eq!(
                    (before.len(), before.modified().ok()),
                    (after.len(), after.modified().ok())
                );
            }
            Step::Restore => std::fs::write(&p, &good).expect("restore"),
            Step::Ask(request) => {
                writeln!(stdin, "{request}").expect("write");
                stdin.flush().expect("flush");
                let mut line = String::new();
                stdout.read_line(&mut line).expect("a reply");
                let line = line.trim_end().to_string();
                assert_eq!(
                    line,
                    one_shot(request),
                    "reply to {request} differs from a fresh server's"
                );
                asked += 1;
            }
        }
    }
    // The call right after the in-place rewrite must be refused, not merely equal to a fresh reply.
    let tampered_reply = {
        let request = node(&p, &minted);
        std::fs::write(&p, tampered_bytes(&good)).expect("tamper");
        let r: Value = serde_json::from_str(&one_shot(&request)).expect("json");
        std::fs::write(&p, &good).expect("restore");
        r
    };
    assert_eq!(tampered_reply["result"]["isError"], json!(true));
    drop(stdin);
    assert_eq!(child.wait().expect("exits").code(), Some(0));
    assert!(asked >= 10, "only {asked} calls were compared");
}

/// **A path a model names must be a regular file.** A FIFO with no writer blocked the open forever
/// and `/dev/stdin` read this server's own protocol stream, so either one hung the session. Both tools
/// now refuse such a path at once. The replies are awaited on a thread with a deadline, so the old
/// behaviour fails this test instead of hanging it.
#[cfg(unix)]
#[test]
fn a_path_that_is_not_a_regular_file_is_refused_at_once() {
    use std::io::{BufRead, BufReader};

    let dir = stdio_scratch("not-a-file");
    let fifo = dir.join("fifo");
    let made = Command::new("mkfifo")
        .arg(&fifo)
        .status()
        .expect("mkfifo runs");
    assert!(made.success());

    let mut child = Command::new(env!("CARGO_BIN_EXE_ethos-parser"))
        .arg("mcp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("runs");
    let mut stdin = child.stdin.take().expect("stdin");
    let requests = [
        call("extract", json!({ "path": fifo }), 1),
        call("ground", json!({ "representation": fifo }), 2),
        call("extract", json!({ "path": "/dev/stdin" }), 3),
        // A character device: refused before it is opened, not read up to the ceiling.
        call("extract", json!({ "path": "/dev/null" }), 4),
    ];
    for request in &requests {
        writeln!(stdin, "{request}").expect("write");
    }
    stdin.flush().expect("flush");

    let stdout = child.stdout.take().expect("stdout");
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines().take(4) {
            let _ = tx.send(line.expect("a line"));
        }
    });
    for _ in &requests {
        let line = rx
            .recv_timeout(std::time::Duration::from_secs(10))
            .unwrap_or_else(|_| {
                let _ = child.kill();
                panic!("the server did not answer: a non-regular path hung it")
            });
        let reply: Value = serde_json::from_str(&line).expect("json");
        assert_eq!(reply["result"]["isError"], json!(true), "{reply}");
        assert!(
            reply["result"]["content"][0]["text"]
                .as_str()
                .unwrap_or("")
                .contains("not a regular file"),
            "{reply}"
        );
    }
    drop(stdin);
    assert_eq!(child.wait().expect("exits").code(), Some(0));
}

/// **A line whose process fails is answered with an internal error, and the session goes on.**
///
/// Each line is answered by a process of its own running the server's binary. A copy of the binary
/// serves one line, then is deleted under the running server, so every later line's process fails
/// to start. The failure this catches: a failed line that ends the session, is left unanswered, or
/// is answered under another id; a notification answered.
#[cfg(unix)]
#[test]
fn a_line_whose_process_fails_is_answered_and_the_session_goes_on() {
    use std::io::{BufRead, BufReader};

    let dir = stdio_scratch("gone");
    let copy = dir.join("ethos-parser");
    std::fs::copy(env!("CARGO_BIN_EXE_ethos-parser"), &copy).expect("copy the binary");
    // Linux refuses to run a file still open for writing (ETXTBSY), and a process another test
    // forked while the copy was being written holds it open until that process execs. CI run
    // 39021650604 failed here so; the copy is free a moment later.
    let mut tries = 0;
    let mut child = loop {
        let spawned = Command::new(&copy)
            .arg("mcp")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn();
        match spawned {
            Err(e) if e.kind() == std::io::ErrorKind::ExecutableFileBusy && tries < 100 => {
                tries += 1;
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            spawned => break spawned.expect("runs"),
        }
    };
    let mut stdin = child.stdin.take().expect("stdin");
    let mut stdout = BufReader::new(child.stdout.take().expect("stdout"));
    let initialize = json!({ "jsonrpc": "2.0", "id": 0, "method": "initialize", "params": {} });
    writeln!(stdin, "{initialize}").expect("write");
    let mut first = String::new();
    stdout.read_line(&mut first).expect("a reply");
    let first: Value = serde_json::from_str(&first).expect("json");
    assert_eq!(
        first["result"]["serverInfo"]["name"],
        json!("ethos-parser"),
        "{first}"
    );

    std::fs::remove_file(&copy).expect("delete the binary");
    let requests = [
        call("extract", json!({ "path": "/nonexistent.pdf" }), 5),
        json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
        json!({ "jsonrpc": "2.0", "id": 6, "method": "ping" }),
    ];
    for request in &requests {
        writeln!(stdin, "{request}").expect("write");
    }
    drop(stdin);
    let replies: Vec<Value> = stdout
        .lines()
        .map(|l| serde_json::from_str(&l.expect("a line")).expect("json"))
        .collect();
    assert_eq!(
        replies.len(),
        2,
        "the notification is not answered: {replies:?}"
    );
    for (reply, id) in replies.iter().zip([5, 6]) {
        assert_eq!(reply["id"], json!(id), "{reply}");
        assert_eq!(reply["error"]["code"], json!(-32603), "{reply}");
    }
    assert_eq!(child.wait().expect("exits").code(), Some(0));
}
