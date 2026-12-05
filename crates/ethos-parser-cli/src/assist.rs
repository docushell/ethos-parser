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

//! `extract --assist`'s drafting model, asked through `ethos-parser-assist`, a separate binary on
//! its own toolchain (`assist/README.md`, decision #149). This process finds it as it finds the
//! recognizer — `ETHOS_PARSER_ASSIST`, or beside `ethos-parser` — checks that it draws and asks as
//! this build reads, and runs `ethos-parser-assist ask SERVER FILE PAGES [MODEL] <PDF`, which writes
//! FILE. `extract` then reads FILE as `--assist-answers FILE` does, so the output is a function of
//! the PDF and FILE alone, and this process opens no socket and renders nothing. The API key,
//! `ETHOS_PARSER_ASSIST_KEY`, reaches the child in the environment it inherits, never in argv.
//!
//! `--ocr-undecoded` runs the same binary's `render --without-images` for each page whose fonts
//! left text undecoded, which the recognizer then reads ([`Renderer`], decision #199).

use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Command, Stdio};

use ethos_parser_core::{EngineError, ASSIST_RENDERER, ASSIST_REQUEST_V1};

use crate::recognizer::{located, missing};

/// The environment variable that names the assist binary.
pub(crate) const ENV: &str = "ETHOS_PARSER_ASSIST";

/// Ask the server at `server` to read `pages` (1-based) of `pdf`, writing or resuming the replies
/// file `file`. The child's progress goes to stderr as it comes. Its exit is named: 3, pages it
/// could not render, is said on stderr and FILE is read as it stands; 4 is
/// `assist-server-unreachable`; 5 is the child's refusal, `assist-answers-*` as the merge refuses
/// it and any other as `assist-` and the child's name; anything else is the child's last word.
///
/// No timeout is set: the child bounds each request (its `curl` has a time limit), and a child
/// that hangs otherwise hangs `extract`, as a hung recognizer hangs `--ocr`.
pub(crate) fn ask(
    server: &str,
    file: &Path,
    pages: &[u32],
    model: Option<&str>,
    pdf: &[u8],
) -> Result<(), EngineError> {
    let path = located(ENV, "ethos-parser-assist")?;
    if !path.is_file() {
        return Err(missing(format!(
            "assist binary `{}`: --assist asks a model through ethos-parser-assist, which must sit \
             beside ethos-parser or be named by {ENV}",
            path.display()
        )));
    }
    let named = Command::new(&path)
        .arg("identity")
        .output()
        .map_err(|e| missing(format!("assist binary `{}`: {e}", path.display())))?;
    if !named.status.success() {
        return Err(missing(format!(
            "assist binary `{}` did not state its identity ({}): {}",
            path.display(),
            named.status,
            String::from_utf8_lossy(&named.stderr).trim()
        )));
    }
    let identity: serde_json::Value = serde_json::from_slice(&named.stdout).unwrap_or_default();
    if identity["renderer"] != ASSIST_RENDERER || identity["request"] != ASSIST_REQUEST_V1 {
        return Err(missing(format!(
            "assist binary `{}` states {}; this build reads pages drawn by `{ASSIST_RENDERER}` and \
             asked as `{ASSIST_REQUEST_V1}`",
            path.display(),
            String::from_utf8_lossy(&named.stdout).trim()
        )));
    }

    let pages: Vec<String> = pages.iter().map(u32::to_string).collect();
    let mut child = Command::new(&path)
        .arg("ask")
        .arg(server)
        .arg(file)
        .arg(pages.join(","))
        .args(model)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| missing(format!("assist binary `{}`: {e}", path.display())))?;
    // Its stderr is passed on from a thread of its own while the PDF is written, so a child that
    // says much before it reads cannot stall either side, and read as bytes, a line that is not
    // UTF-8 passed on lossily rather than closing the pipe. A child that refuses before it reads
    // has closed its stdin, and says why there.
    let stderr = BufReader::new(child.stderr.take().expect("piped"));
    let echo = std::thread::spawn(move || {
        let mut said = String::new();
        for line in stderr.split(b'\n') {
            let Ok(line) = line else { break };
            said = String::from_utf8_lossy(&line).into_owned();
            let _ = writeln!(std::io::stderr(), "{said}");
        }
        said
    });
    let _ = child.stdin.take().expect("piped").write_all(pdf);
    let said = echo.join().unwrap_or_default();
    let status = child.wait()?;
    let refusal = said
        .strip_prefix("ethos-parser-assist: ")
        .and_then(|s| s.split_once(": "))
        .map(|(name, detail)| (name.to_owned(), detail.to_owned()));
    match (status.code(), refusal) {
        (Some(0), _) => Ok(()),
        (Some(3), _) => {
            let _ = writeln!(
                std::io::stderr(),
                "engine: ethos-parser-assist could not render every page asked; FILE holds no \
                 reply to those [assist-page-not-rendered]"
            );
            Ok(())
        }
        (Some(4), Some((_, detail))) => Err(EngineError::Io {
            detail: format!("assist-server-unreachable: {detail}"),
        }),
        (Some(5), Some((what, detail))) if what.starts_with("assist-answers-") => {
            Err(EngineError::Malformed { what, detail })
        }
        (Some(5), Some((name, detail))) => Err(EngineError::Unsupported {
            what: format!("assist-{name}"),
            detail,
        }),
        (code, _) => Err(EngineError::Io {
            detail: format!(
                "ethos-parser-assist stopped ({}): {said}",
                code.map_or("by a signal".into(), |c| format!("exit {c}"))
            ),
        }),
    }
}

/// `--ocr-undecoded`'s renderer (decision #199): `ethos-parser-assist render --without-images`,
/// run once per page its fonts left text undecoded on, the PDF the engine read on its stdin and the
/// PNG on its stdout, so the page drawn is the page read.
pub(crate) struct Renderer<'a> {
    path: std::path::PathBuf,
    identity: String,
    pdf: &'a [u8],
}

impl<'a> Renderer<'a> {
    /// Find the assist binary and read the renderer it states for a drawing without images.
    pub(crate) fn find(pdf: &'a [u8]) -> Result<Self, EngineError> {
        let path = located(ENV, "ethos-parser-assist")?;
        if !path.is_file() {
            return Err(missing(format!(
                "assist binary `{}`: --ocr-undecoded draws pages with ethos-parser-assist, which \
                 must sit beside ethos-parser or be named by {ENV}",
                path.display()
            )));
        }
        let named = Command::new(&path)
            .arg("identity")
            .output()
            .map_err(|e| missing(format!("assist binary `{}`: {e}", path.display())))?;
        // A binary that fails is not taken at its word, whatever it printed first (PR 83's review).
        if !named.status.success() {
            return Err(missing(format!(
                "assist binary `{}` did not state its identity ({}): {}",
                path.display(),
                named.status,
                String::from_utf8_lossy(&named.stderr).trim()
            )));
        }
        let stated: serde_json::Value = serde_json::from_slice(&named.stdout).unwrap_or_default();
        let Some(identity) = stated["renderer_without_images"].as_str() else {
            return Err(missing(format!(
                "assist binary `{}` states no renderer for a drawing without images: {}",
                path.display(),
                String::from_utf8_lossy(&named.stdout).trim()
            )));
        };
        Ok(Self {
            identity: identity.to_owned(),
            path,
            pdf,
        })
    }
}

impl ethos_parser_pdf::RenderPage for Renderer<'_> {
    fn identity(&self) -> &str {
        &self.identity
    }

    /// Exit 4 is a page whose Type3 glyphs draw images, `type3-glyph-images`; 1 any other page it
    /// does not draw, `render-failed`, its last line on stderr. Anything else is the binary
    /// failing, which ends the extraction.
    fn render(&mut self, page: u32) -> Result<Result<Vec<u8>, String>, EngineError> {
        let mut child = Command::new(&self.path)
            .args(["render", "--without-images", "-"])
            .arg(page.to_string())
            .arg("-")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| missing(format!("assist binary `{}`: {e}", self.path.display())))?;
        // Written from a thread of its own, so a child that answers before it has read every byte
        // cannot stall either side.
        let (mut stdin, pdf) = (child.stdin.take().expect("piped"), self.pdf);
        let out = std::thread::scope(|s| {
            s.spawn(move || {
                let _ = stdin.write_all(pdf);
            });
            child.wait_with_output()
        })?;
        let said = String::from_utf8_lossy(&out.stderr);
        let said = said.lines().last().unwrap_or_default().trim().to_owned();
        match out.status.code() {
            Some(0) => Ok(Ok(out.stdout)),
            Some(4) => {
                let _ = writeln!(std::io::stderr(), "engine: {said}");
                Ok(Err("type3-glyph-images".into()))
            }
            Some(1) => {
                let _ = writeln!(std::io::stderr(), "engine: {said}");
                Ok(Err("render-failed".into()))
            }
            _ => Err(EngineError::Io {
                detail: format!(
                    "assist binary `{}` failed drawing page {page}: {said}",
                    self.path.display()
                ),
            }),
        }
    }
}
