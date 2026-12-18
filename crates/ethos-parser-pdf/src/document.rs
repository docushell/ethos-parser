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

//! The opened-document handle (`docs/04-ARCHITECTURE.md` §2.1).
//!
//! # Single load
//!
//! A document is opened **once** and shared by every stage. This is a correctness rule before it
//! is a performance one: two loads can disagree, and a classifier that saw a different object
//! graph from the extractor is a silent divergence with no diagnostic. Borrowed from
//! pdf-inspector, which gets this right (parity checklist P11).
//!
//! `classify` takes `&Document` today; M3's `extract` will take the same `&Document`. Nothing
//! below the CLI opens a file.

use std::collections::{BTreeMap, HashSet};
use std::path::Path;
use std::sync::Arc;

use ethos_parser_core::{EngineError, Profile, Sha256Hex};

use crate::freed::Sections;
use crate::opening::{defer, length_at, Lengths};

/// A PDF that has been read, validated as a PDF, and parsed once.
///
/// Holds the source bytes' digest alongside the parsed object graph, so every artifact derived
/// from this handle can bind to the exact bytes that produced it without re-reading the file.
pub struct Document {
    inner: lopdf::Document,
    source_sha256: Sha256Hex,
    byte_len: usize,
    /// Page object ids keyed by their **1-based** page number, as `lopdf` reports them.
    pages: Vec<(u32, lopdf::ObjectId)>,
    /// How many cross-reference entries the bounded repair padded, if it ran.
    ///
    /// `None` means the document parsed as written — the overwhelmingly common case, and the
    /// only one v0 had. `Some(n)` makes the repair visible to every stage so the artifact can
    /// declare it; a repaired open that produced an artifact indistinguishable from an
    /// unrepaired one would be exactly the silent repair `docs/01-CONTRACT.md` §12 forbids.
    xref_entries_padded: Option<u32>,
    /// How many bytes past the last `%%EOF` the bounded trim dropped, if it ran (decision #177).
    ///
    /// `None` means the document parsed as written, exactly as for `xref_entries_padded` above,
    /// and for the same §12 reason: a trimmed open that produced an artifact indistinguishable
    /// from an untrimmed one would be a silent repair.
    bytes_trimmed_after_eof: Option<u32>,
    /// The `xref_repair` this document was opened under, which decided whether the repair could
    /// run. `extract` refuses a profile naming another (review 2026-09-26).
    opened_under: ethos_parser_core::XrefRepair,
    /// Whether the backend decrypted this document with the empty user password at load.
    ///
    /// `lopdf` authenticates the empty password itself, decrypts every object and removes
    /// `/Encrypt` from the trailer before `open_bytes`'s encryption check runs, so a document
    /// whose user password is empty — one carrying an owner password alone, say — reads exactly
    /// as an unencrypted one would and the check has nothing left to refuse. Every artifact from
    /// such an open declares it (`limitations::ENCRYPTED_EMPTY_USER_PASSWORD`), because a
    /// consumer cannot otherwise tell that the bytes it binds to are ciphertext.
    opened_encrypted: bool,
    /// Parsed fonts, keyed by `(font dictionary object id, resource name)`.
    ///
    /// Fonts are shared document-wide through inherited `/Resources`, and parsing one means
    /// inflating and reading its `/ToUnicode` CMap and embedded font program — so re-parsing
    /// per page multiplied that work by the page count on long documents. The resource name is
    /// part of the key because it is baked into a `Font`'s error strings and its widths-absent
    /// limitation prose: one object referenced under two names must not share those bytes, or
    /// a limitation recorded on a later page would carry an earlier page's name. A `Mutex`
    /// rather than a `RefCell` so the handle stays `Sync`.
    font_cache: std::sync::Mutex<BTreeMap<(lopdf::ObjectId, String), Arc<crate::fonts::Font>>>,
    /// Parsed `/ToUnicode` CMaps, one per stream, against one budget for the whole document.
    tounicode: crate::cmap::ToUnicodeCache,
    /// The first object the file writes as a stream and `lopdf` read as its bare dictionary, if
    /// any. Only the writers refuse it: a rewrite would copy the dictionary alone.
    lost_stream: Option<lopdf::ObjectId>,
    /// The catalog's default optional-content configuration (decision #139), read the first time
    /// a page asks and once for the document.
    layers: std::sync::OnceLock<crate::layers::OptionalContent>,
}

impl core::fmt::Debug for Document {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        // `lopdf::Document` is large and its Debug output is not deterministic-friendly. A
        // handle's identity is its source digest and shape.
        f.debug_struct("Document")
            .field("source_sha256", &self.source_sha256.as_str())
            .field("byte_len", &self.byte_len)
            .field("page_count", &self.pages.len())
            .field("xref_entries_padded", &self.xref_entries_padded)
            .field("bytes_trimmed_after_eof", &self.bytes_trimmed_after_eof)
            .field("opened_encrypted", &self.opened_encrypted)
            .finish()
    }
}

impl Document {
    /// Open a PDF from disk.
    ///
    /// # Errors
    ///
    /// See [`Document::open_bytes`]; plus [`EngineError::Io`] if the file cannot be read.
    pub fn open(path: &Path, profile: &Profile) -> Result<Self, EngineError> {
        let bytes = std::fs::read(path).map_err(|e| EngineError::Io {
            detail: format!("{}: {e}", path.display()),
        })?;
        Self::open_bytes(&bytes, profile)
    }

    /// Open a PDF from memory.
    ///
    /// # Errors
    ///
    /// - [`EngineError::Unsupported`] — the bytes are not a PDF (magic check; the extension is
    ///   never consulted)
    /// - [`EngineError::Encrypted`] — the document is password-protected. **Its own variant**,
    ///   never folded into "malformed" or "complex": a human can supply a password, and no amount
    ///   of retrying fixes it otherwise. This check is explicit because `lopdf` *succeeds* on an
    ///   encrypted document and reports zero pages, which would otherwise read as an empty
    ///   document rather than a locked one. A locked document whose cross-reference sections
    ///   cannot be read is malformed: `lopdf` never loads it.
    /// - [`EngineError::Malformed`] — the document violates the PDF specification. Includes the
    ///   known-hostile `synthetic/table-regular-grid`, whose xref entries are 19 bytes where PDF
    ///   32000-1 §7.5.4 requires 20.
    /// - [`EngineError::MissingPart`] — a required structure is absent.
    /// - [`EngineError::ResourceLimit`] — a `/W` array entry above [`W_ENTRY_MAX`], refused
    ///   before `lopdf` reads the file.
    pub fn open_bytes(bytes: &[u8], profile: &Profile) -> Result<Self, EngineError> {
        // Magic first, always. An encrypted or wrong-magic file is refused here and never
        // reaches the repair below — repairing either was never on the table
        // (`docs/01-CONTRACT.md` §12).
        crate::magic::check_pdf_magic(bytes)?;

        // Before `lopdf` reads a byte. It allocates a cross-reference stream's `/W` field widths
        // before reading the stream, and a failed allocation aborts the process: no `Result` and
        // no `catch_unwind` survives it, so one 454-byte file ended an MCP session (review
        // 2026-09-26). It resolves an indirect `/Length` while it reads the stream, and a stack
        // that overflows aborts the process too: [`Sections::read`] follows each number first
        // (decision #208).
        let lengths = scan_names(bytes)?;

        // The document as written, first. The repairs are a fallback and nothing else: a
        // well-formed document never goes near them, so the common path is byte-for-byte the v0
        // path and cannot have changed behaviour. **This `match` is the whole blast radius of
        // both repairs** — neither is reachable except through the `Err` arm, so no document that
        // loads as written can be altered by either, whatever its bytes look like.
        let mut loaded = std::borrow::Cow::Borrowed(bytes);
        let (mut inner, sections, repaired) = match read_and_load(bytes, &lengths) {
            Ok((doc, sections)) => (doc, sections, Repaired::default()),
            Err(original) => {
                match Self::repair_and_reload(bytes, &lengths, profile, &original) {
                    Some((doc, sections, repaired, fixed)) => {
                        loaded = fixed.into();
                        (doc, sections, repaired)
                    }
                    // The ORIGINAL error, not one about the repair. A caller asked why this
                    // document failed; "the repair did not apply" answers a question nobody
                    // asked and hides the one they did.
                    None => return Err(original),
                }
            }
        };

        // Explicit, and before anything reads the page tree. `lopdf` returns Ok for an encrypted
        // document and then reports zero pages — so without this check a locked file classifies
        // as a zero-page document and exits 1 instead of 2.
        if inner.is_encrypted() {
            return Err(EngineError::Encrypted {
                detail: "document is encrypted; a password is required to read it".into(),
            });
        }

        // What the file's cross-reference sections say, which `lopdf` does not always read. An
        // object a later revision deleted loaded from an older section because `lopdf` records no
        // free entry (review 2026-09-26). Read as live, a deleted comment or redacted text is
        // evidence, and a writer puts it back on the page.
        if let Some((number, generation)) = sections
            .deleted
            .iter()
            .find_map(|&n| inner.objects.range((n, 0)..=(n, u16::MAX)).next())
            .map(|(id, _)| *id)
        {
            return Err(EngineError::Malformed {
                what: "pdf object".into(),
                detail: format!(
                    "object {number} {generation} R was deleted by a later revision and read from \
                     an earlier one"
                ),
            });
        }
        if !sections.agree_with(&inner.reference_table, &loaded) {
            drop(inner);
            inner = sections.reload(&loaded, &lengths)?;
        }
        // `lopdf` keeps an object under the number its header states, which no section may list. An
        // object no section lists is undefined, and a reference to it is null (PDF 32000-1
        // §7.3.10).
        inner.objects.retain(|&id, _| sections.list(id));
        // `lopdf` leaves the key where it does not follow it, and a writer copies it.
        inner.trailer.remove(b"XRefStm");

        // An object stream that the cross-reference table itself lists as a compressed object is
        // malformed (PDF 32000-1 §7.5.7 stores no stream inside an object stream), and lopdf
        // 0.44.0's encrypted loader resolves that conflict in `HashMap` iteration order — so the
        // same bytes could load as different objects in two runs. Refused before anything reads
        // them. The unencrypted loader resolves it in cross-reference order and needs no guard.
        if inner.was_encrypted() {
            if let Some((object, container)) = nested_object_stream(&inner) {
                return Err(EngineError::Malformed {
                    what: "object stream".into(),
                    detail: format!(
                        "object {object} is stored in object stream {container}, which the \
                         cross-reference table does not list as an uncompressed object"
                    ),
                });
            }
            // An object `lopdf` did not decrypt keeps its ciphertext, which every later stage reads
            // as text: one annotation's `/Contents` a byte short was read as its text, `extracted`,
            // exit 0 (review 2026-09-26).
            decrypt_again(&loaded, &mut inner)?;
        }

        // `lopdf` drops an object it cannot parse, and leaves a stream whose `/Length` it could not
        // resolve at once without its data, or with what a length it never checked takes. Every
        // later lookup reads the loss as an absence: an annotation, a field or a `/ToUnicode` gone
        // without a word, and a writer copying the document writes the loss out. Refused here,
        // once, before anything reads the document.
        if let Some((id, why)) = unloaded_in_use(&loaded, &inner) {
            return Err(EngineError::Malformed {
                what: "pdf object".into(),
                detail: format!("object {} {} R {why}", id.0, id.1),
            });
        }

        resolve_stream_filters(&mut inner);

        let pages = walk_page_tree(&inner)?;
        let lost_stream = lost_stream(bytes, &inner);

        Ok(Self {
            // **The ORIGINAL bytes**, deliberately, even after a repair. The artifact must bind
            // to the file the caller actually has: a digest over the repaired bytes would match
            // nothing on disk, and `grounding-check --source-artifact` would report `mismatched`
            // against the very document that produced the artifact.
            source_sha256: Sha256Hex::from_hex(&ethos_parser_core::sha256_hex_bytes(bytes))
                .expect("sha256 hex is always well formed"),
            byte_len: bytes.len(),
            pages,
            opened_encrypted: inner.was_encrypted(),
            inner,
            xref_entries_padded: repaired.xref_entries_padded,
            bytes_trimmed_after_eof: repaired.bytes_trimmed_after_eof,
            opened_under: profile.xref_repair,
            font_cache: std::sync::Mutex::new(BTreeMap::new()),
            tounicode: crate::cmap::ToUnicodeCache::default(),
            lost_stream,
            layers: std::sync::OnceLock::new(),
        })
    }

    /// The font cache, recovering the guard rather than propagating poison.
    ///
    /// These two call sites read `.expect("font cache lock is never poisoned: no panics while
    /// held")` until v2-S15. The invariant was true and nothing enforced it: it holds only because
    /// no caller currently panics inside the critical section, and it stops holding the first time
    /// someone widens one. The failure that follows is out of all proportion to the cause — under
    /// `panic = "unwind"` (every test and debug build) one panic while the lock is held poisons it
    /// permanently, so every subsequent page panics HERE, turning one bad page into a whole
    /// document of cascading failures with the blame on the cache.
    ///
    /// Poison carries no information this cache needs. The map is a memo of data that is
    /// re-derivable by construction — the values are `Arc<Font>` and the worst case from
    /// proceeding is parsing a font twice, which is already possible under the race two rayon
    /// workers can lose on a cold entry. So recover the guard and carry on.
    ///
    /// `parking_lot::Mutex` would remove poisoning outright; it is a dependency, and this buys the
    /// same thing for zero new crates (`docs/04-ARCHITECTURE.md` §5).
    fn fonts(
        &self,
    ) -> std::sync::MutexGuard<'_, BTreeMap<(lopdf::ObjectId, String), Arc<crate::fonts::Font>>>
    {
        self.font_cache
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// A cached parse of the font at `oid` under resource name `id`, if any page loaded it.
    pub(crate) fn cached_font(
        &self,
        oid: lopdf::ObjectId,
        id: &str,
    ) -> Option<Arc<crate::fonts::Font>> {
        self.fonts().get(&(oid, id.to_string())).cloned()
    }

    /// The first object the file writes as a stream and `lopdf` read without its data, if any.
    pub(crate) fn lost_stream(&self) -> Option<lopdf::ObjectId> {
        self.lost_stream
    }

    /// The document's parsed `/ToUnicode` CMaps.
    pub(crate) fn tounicode(&self) -> &crate::cmap::ToUnicodeCache {
        &self.tounicode
    }

    /// Record a parsed font for reuse by later pages.
    pub(crate) fn cache_font(&self, oid: lopdf::ObjectId, id: &str, font: Arc<crate::fonts::Font>) {
        self.fonts().insert((oid, id.to_string()), font);
    }

    /// The two bounded repairs, attempted only after a normal parse failed.
    ///
    /// Returns the document, what its sections say, what was repaired, and the repaired bytes it
    /// loaded from.
    ///
    /// Returns `None` — leaving the caller to report the original error — when the profile
    /// disables the repairs, when the failure is not a structural one, or when every
    /// precondition of [`crate::xref::repair_xref`] and [`crate::xref::trim_after_eof`] that
    /// could apply does not hold.
    ///
    /// **The trim runs first, and the pad is then evaluated against the trimmed bytes.** The
    /// order is not a preference: bytes past the last `%%EOF` are not part of the document at
    /// all (PDF 32000-1 §7.5.5), so dropping them is a normalization rather than a guess — and
    /// every precondition [`crate::xref::repair_xref`] states is *about the end of the file*
    /// ("the table is the last structure", "every in-use offset precedes the table"). Judging
    /// those against a file that carries somebody's appended noise judges them against the wrong
    /// file. A document needing both repairs therefore gets both, each declared on the artifact.
    ///
    /// **This order was measured, not reasoned into.** `tests/robustness.rs` mutates every
    /// fixture, and with the trim offered only *after* the pad, `synthetic/table-regular-grid` —
    /// the 19-byte fixture — stopped surviving `junk-after-eof`: the pad produced bytes that
    /// still carried the tail, the trim produced bytes that still carried 19-byte entries, and
    /// neither loaded alone. One corpus document went down, which is the whole reason the suite
    /// pins its survivors.
    fn repair_and_reload(
        bytes: &[u8],
        lengths: &Lengths,
        profile: &Profile,
        original: &EngineError,
    ) -> Option<(lopdf::Document, Sections, Repaired, Vec<u8>)> {
        if !profile.xref_repair.is_enabled() {
            return None;
        }
        // Only a structural failure is a repair candidate. An encrypted document reports
        // `encrypted`, and a missing part reports `missing_part`; neither is a 19-byte xref
        // table or an appended tail, and trying anyway would be the start of general recovery.
        if original.code() != "malformed" {
            return None;
        }

        // The document as its writer ended it. Under a profile naming the older policy this is
        // the original bytes untouched, so that policy's behaviour is byte-for-byte what it was.
        let trim = profile
            .xref_repair
            .trims_after_eof()
            .then(|| crate::xref::trim_after_eof(bytes).ok())
            .flatten();
        let bytes_trimmed_after_eof = trim.as_ref().map(|t| t.bytes_trimmed);
        let candidate: &[u8] = trim.as_ref().map_or(bytes, |t| t.bytes.as_slice());

        // The trim alone may be the whole repair.
        if bytes_trimmed_after_eof.is_some() {
            if let Ok((doc, sections)) = read_and_load(candidate, lengths) {
                return Some((
                    doc,
                    sections,
                    Repaired {
                        xref_entries_padded: None,
                        bytes_trimmed_after_eof,
                    },
                    candidate.to_vec(),
                ));
            }
        }

        let repair = crate::xref::repair_xref(candidate).ok()?;
        // The repaired bytes must parse cleanly. If they do not, the document had something else
        // wrong with it and the original error is still the honest answer.
        let (doc, sections) = read_and_load(&repair.bytes, lengths).ok()?;
        Some((
            doc,
            sections,
            Repaired {
                xref_entries_padded: Some(repair.entries_padded),
                bytes_trimmed_after_eof,
            },
            repair.bytes,
        ))
    }

    /// The `xref_repair` this document was opened under.
    pub(crate) fn opened_under(&self) -> ethos_parser_core::XrefRepair {
        self.opened_under
    }

    /// How many cross-reference entries the bounded repair padded, or `None` if it did not run.
    pub fn xref_entries_padded(&self) -> Option<u32> {
        self.xref_entries_padded
    }

    /// How many bytes past the last `%%EOF` the bounded trim dropped, or `None` if it did not run.
    pub fn bytes_trimmed_after_eof(&self) -> Option<u32> {
        self.bytes_trimmed_after_eof
    }

    /// Whether the backend decrypted this document with the empty user password at load.
    pub fn opened_encrypted(&self) -> bool {
        self.opened_encrypted
    }

    /// Digest of the exact source bytes this handle was built from.
    pub fn source_sha256(&self) -> &Sha256Hex {
        &self.source_sha256
    }

    /// Size of the source in bytes.
    pub fn byte_len(&self) -> usize {
        self.byte_len
    }

    /// Total pages in the document.
    ///
    /// Distinct from the number **sampled**: the whole point of bounded classification is that
    /// this number does not drive cost.
    pub fn page_count(&self) -> u32 {
        u32::try_from(self.pages.len()).unwrap_or(u32::MAX)
    }

    /// Page numbers and object ids in document order, **1-based**.
    ///
    /// `lopdf` already keys pages from 1; this preserves that rather than re-deriving it, so
    /// there is no place for an off-by-one to enter. pdf-inspector carries a 0-vs-1 inconsistency
    /// between two of its own result types; one indexing origin, established at the boundary, is
    /// how that is avoided.
    pub(crate) fn pages(&self) -> &[(u32, lopdf::ObjectId)] {
        &self.pages
    }

    /// The underlying parsed document, for stage implementations in this crate.
    pub(crate) fn inner(&self) -> &lopdf::Document {
        &self.inner
    }

    /// The catalog's default optional-content configuration (decision #139).
    pub(crate) fn layers(&self) -> &crate::layers::OptionalContent {
        self.layers
            .get_or_init(|| crate::layers::OptionalContent::read(&self.inner))
    }
}

/// Which bounded repair opened a document, if either did.
///
/// One struct rather than a widening tuple: with two repair classes the tuple at the call site
/// stopped saying which number meant what, and a third would be worse. Both fields `None` is the
/// overwhelmingly common case — the document parsed as written.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Repaired {
    xref_entries_padded: Option<u32>,
    bytes_trimmed_after_eof: Option<u32>,
}

/// `lopdf`'s load, but for what [`Reads::finish`] does: it decodes the cross-reference streams
/// alone, each held to [`crate::budget::MAX_DECODED_BYTES`] (review 2026-09-25). They are those
/// [`Sections::read`] has decoded and counted, decoded again; the newest at most once more, where a
/// `/Prev` names its own section.
///
/// Call it only on bytes whose sections [`Sections::read`] has read and [`Reads::place`] has
/// counted, or on a copy that states them. On others `lopdf` may abort the process or read without
/// bound.
///
/// [`Reads::finish`]: crate::opening::Reads::finish
/// [`Reads::place`]: crate::opening::Reads::place
pub(crate) fn load(bytes: &[u8]) -> Result<lopdf::Document, EngineError> {
    let limit = crate::budget::MAX_DECODED_BYTES;
    let mut options = lopdf::LoadOptions::with_max_decompressed_size(limit);
    options.filter = Some(defer);
    lopdf::Document::load_mem_with_options(bytes, options).map_err(map_lopdf_error)
}

/// What the sections of `bytes` say, and the document `lopdf` loads from them.
fn read_and_load(
    bytes: &[u8],
    lengths: &Lengths,
) -> Result<(lopdf::Document, Sections), EngineError> {
    let sections = Sections::read(bytes, lengths)?;
    Ok((sections.load(bytes, lengths)?, sections))
}

/// Map `lopdf`'s failure modes onto the routable taxonomy.
///
/// The mapping is the point: a caller must be able to tell "encrypted" from "malformed" from
/// "unsupported" without parsing a message. LiteParse returns exit 1 for password-protected,
/// invalid-header, corrupt-header **and** a missing file, identically to "this document is
/// complex" (parity checklist L16) — failing closed with an indistinguishable signal.
pub(crate) fn map_lopdf_error(e: lopdf::Error) -> EngineError {
    use lopdf::Error as L;
    match e {
        L::Decompress(lopdf::DecompressError::MemoryLimitExceeded { limit }) => {
            EngineError::ResourceLimit {
                limit: "decoded bytes of a cross-reference or object stream".into(),
                configured: limit.to_string(),
            }
        }
        L::Decryption(d) => EngineError::Encrypted {
            detail: d.to_string(),
        },
        L::InvalidPassword => EngineError::Encrypted {
            detail: "invalid password".into(),
        },
        L::IO(io) => EngineError::Io {
            detail: io.to_string(),
        },
        L::Unimplemented(what) => EngineError::Unsupported {
            what: "pdf feature".into(),
            detail: what.to_string(),
        },
        L::DictKey(key) => EngineError::MissingPart {
            part: format!("dictionary key {key}"),
        },
        L::MissingXrefEntry => EngineError::MissingPart {
            part: "xref entry".into(),
        },
        L::NoOutline => EngineError::MissingPart {
            part: "document outline".into(),
        },
        other => EngineError::Malformed {
            what: "pdf structure".into(),
            detail: other.to_string(),
        },
    }
}

/// The largest of a `/W` array's first three integers that reaches `lopdf`.
///
/// `lopdf` 0.44 reads a cross-reference stream by zero-allocating one buffer per field width
/// (`parser_aux.rs:568`), so `/W [70368744177664 4 2]` asks for 64 TiB. No cross-reference field
/// is wider than 8 bytes, but [`scan_names`] reads every `/W` in the file, and a CIDFont's `/W`
/// opens with CIDs and glyph widths. 2^20 sits far above those and far below any allocation a
/// machine refuses: three buffers of 1 MiB at most.
const W_ENTRY_MAX: i64 = 1 << 20;

/// Every `/Length` in `bytes`, or the refusal of a `/W` entry above [`W_ENTRY_MAX`].
///
/// **Every name in the file**, read once and before `lopdf` reads a byte: it decodes whatever
/// stream `startxref`, `/Prev` or `/XRefStm` names, `/Type /XRef` or not, and reads an object at
/// any offset a section states, and those can point anywhere.
fn scan_names(bytes: &[u8]) -> Result<Lengths, EngineError> {
    use crate::freed::space;
    // Where each run of comments read so far starts and ends: a name may stand in one, so a run
    // read again for every name in it costs the square of the file.
    let mut comments = BTreeMap::new();
    let line_end = |c: &u8| b"\r\n".contains(c);
    let last_line = bytes.iter().rposition(line_end).map_or(0, |i| i + 1);
    let mut skip = |i: usize| {
        let blank = |c: &&u8| b" \t\n\r\0\x0c".contains(c);
        let at = i + bytes[i..].iter().take_while(blank).count();
        // As [`space`], which passes no comment without a line end.
        if bytes.get(at) != Some(&b'%') || at >= last_line {
            return at;
        }
        let read = comments.range(..=at).next_back().map(|(_, &end)| end);
        read.filter(|&end| at < end).unwrap_or_else(|| {
            let end = space(bytes, at);
            comments.insert(at, end);
            end
        })
    };
    let mut lengths = Lengths::new();
    for at in (0..bytes.len()).filter(|&i| bytes[i] == b'/') {
        if let Some((at, entry)) = wide_w_entry(bytes, at, &mut skip) {
            return Err(EngineError::ResourceLimit {
                limit: format!("/W entry {entry} at byte {at}"),
                configured: W_ENTRY_MAX.to_string(),
            });
        }
        let length = name_end(bytes, at, b"Length").and_then(|i| {
            let i = skip(i);
            length_at(bytes, i, &mut skip)
        });
        lengths.extend(length.map(|length| (at, length)));
    }
    Ok(lengths)
}

/// Where `name` ends in the name whose `/` is at `at`, if it starts with it. A byte may be written
/// as `#` and two hexadecimal digits, as `lopdf` reads it, so `/#57` is `/W`. What follows is the
/// caller's to check: a `/W` needs `[`, which `/Width` has not.
fn name_end(bytes: &[u8], at: usize, name: &[u8]) -> Option<usize> {
    let mut i = at + 1;
    for byte in name {
        i += match bytes.get(i..)? {
            [b, ..] if b == byte => 1,
            [b'#', hex @ ..] => {
                let hex = std::str::from_utf8(hex.get(..2)?).ok()?;
                (u8::from_str_radix(hex, 16).ok()? == *byte).then_some(3)?
            }
            _ => return None,
        };
    }
    Some(i)
}

/// The first of the first three integers above [`W_ENTRY_MAX`] in the array of the `/W` whose `/`
/// is at `at`, as its byte offset and its text. An integer too long for `i64` counts as above the
/// ceiling. `skip` is where white space and comments end.
fn wide_w_entry(
    bytes: &[u8],
    at: usize,
    skip: &mut impl FnMut(usize) -> usize,
) -> Option<(usize, String)> {
    let mut i = skip(name_end(bytes, at, b"W")?);
    if bytes.get(i) != Some(&b'[') {
        return None;
    }
    i += 1;
    for _ in 0..3 {
        i = skip(i);
        let sign = usize::from(bytes.get(i).is_some_and(|c| b"+-".contains(c)));
        let digits = bytes[i + sign..]
            .iter()
            .take_while(|c| c.is_ascii_digit())
            .count();
        let end = i + sign + digits;
        // A real, a reference or a nested array: `lopdf` reads no width from this array.
        if digits == 0 || bytes.get(end) == Some(&b'.') {
            break;
        }
        let text = &bytes[i..end];
        let value = std::str::from_utf8(text)
            .ok()
            .and_then(|t| t.parse::<i64>().ok());
        if value.is_none_or(|v| v > W_ENTRY_MAX) {
            return Some((i, String::from_utf8_lossy(text).into_owned()));
        }
        i = end;
    }
    None
}

/// The first compressed object whose container is not an uncompressed object, if any.
fn nested_object_stream(doc: &lopdf::Document) -> Option<(u32, u32)> {
    use lopdf::xref::XrefEntry;
    let entries = &doc.reference_table.entries;
    entries.iter().find_map(|(&object, entry)| match entry {
        XrefEntry::Compressed { container, .. }
            if !matches!(entries.get(container), Some(XrefEntry::Normal { .. })) =>
        {
            Some((object, *container))
        }
        _ => None,
    })
}

/// Every object `lopdf` failed to decrypt at load, decrypted again, or the refusal of the first
/// that does not decrypt.
///
/// `lopdf` 0.44.0 decrypts each object the cross-reference table places at an offset, `/Encrypt`
/// aside, and discards the error when one fails (`reader.rs`, `load_encrypted_document`): the
/// object keeps its ciphertext, and a dictionary keeps it from the failing string on. Each is read
/// again here, undecrypted, and decrypted by `lopdf`'s own `decrypt_object`, which returns the
/// error. An object in an object stream was decrypted with its stream, so the stream stands for it.
///
/// One failure is `lopdf`'s: a signature's `/Contents` is not encrypted, and `lopdf` decrypts it
/// anyway — 3 of 313 real documents encrypted AES failed so, each a form signed for usage rights.
/// An object that fails is decrypted once more by [`decrypt`], which leaves that value as written,
/// and replaces what `lopdf` loaded; one that fails again is refused.
fn decrypt_again(bytes: &[u8], doc: &mut lopdf::Document) -> Result<(), EngineError> {
    use lopdf::xref::XrefEntry;
    let Some(state) = doc.encryption_state.clone() else {
        return Ok(());
    };
    let mut reader = lopdf::Reader {
        buffer: bytes,
        document: lopdf::Document::new(),
        encryption_state: None,
        raw_objects: BTreeMap::new(),
        password: None,
        strict: false,
        max_decompressed_size: Some(crate::budget::MAX_DECODED_BYTES),
    };
    // `lopdf`'s own table, so an indirect `/Length` resolves, but without the rows of objects in
    // object streams: this reader deciphers none, and would unpack them uncounted.
    reader.document.reference_table = doc.reference_table.clone();
    let entries = &mut reader.document.reference_table.entries;
    entries.retain(|_, entry| entry.is_normal());
    let read = |id| reader.get_object(id, &mut HashSet::new()).ok();
    for (&number, entry) in &reader.document.reference_table.entries {
        let XrefEntry::Normal { generation, .. } = *entry else {
            continue;
        };
        let id = (number, generation);
        if Some(id) == state.encrypt_object_id() {
            continue;
        }
        let Some(mut object) = read(id) else {
            continue;
        };
        if lopdf::encryption::decrypt_object(&state, id, &mut object).is_ok() {
            continue;
        }
        let Some(mut object) = read(id) else {
            continue;
        };
        decrypt(&state, id, &mut object).map_err(|e| EngineError::Malformed {
            what: "pdf object".into(),
            detail: format!("object {} {} R did not decrypt: {e}", id.0, id.1),
        })?;
        doc.objects.insert(id, object);
    }
    Ok(())
}

/// `object` decrypted as `lopdf`'s `decrypt_object` decrypts it, except a signature dictionary's
/// `/Contents`, which is left as written: a signer stores it unencrypted, and qpdf reads it so. A
/// signature dictionary is one of `/Type /Sig` carrying `/ByteRange`, qpdf's test, measured: qpdf
/// 12.3.2 encrypts `/Contents` in a dictionary with either alone.
pub(crate) fn decrypt(
    state: &lopdf::EncryptionState,
    id: lopdf::ObjectId,
    object: &mut lopdf::Object,
) -> Result<(), lopdf::encryption::DecryptionError> {
    match object {
        lopdf::Object::Array(items) => items
            .iter_mut()
            .try_for_each(|item| decrypt(state, id, item)),
        lopdf::Object::Dictionary(dict) => {
            let signature = dict.has_type(b"Sig") && dict.has(b"ByteRange");
            dict.iter_mut()
                .filter(|(key, _)| !(signature && key.as_slice() == b"Contents"))
                .try_for_each(|(_, value)| decrypt(state, id, value))
        }
        _ => lopdf::encryption::decrypt_object(state, id, object),
    }
}

/// The first object the cross-reference table lists in use whose data `lopdf` did not load, and
/// why. `/Encrypt` is the exception: `lopdf` removes it on purpose after decrypting. A row at
/// offset 0 is the other: nothing was there to load.
///
/// A stream whose `/Length` `lopdf` could not resolve while it read the stream keeps the position
/// its data starts at. `lopdf` then takes what the length says once every object is there, and
/// checks for no `endstream` behind it, as it does for every other stream: that check is made here.
fn unloaded_in_use(bytes: &[u8], doc: &lopdf::Document) -> Option<(lopdf::ObjectId, String)> {
    use crate::freed::{after, eol};
    use lopdf::xref::XrefEntry;
    let encrypt = doc
        .encryption_state
        .as_ref()
        .and_then(lopdf::EncryptionState::encrypt_object_id);
    for (&number, entry) in &doc.reference_table.entries {
        let id = match *entry {
            XrefEntry::Normal { generation, .. } => (number, generation),
            XrefEntry::Compressed { .. } => (number, 0),
            _ => continue,
        };
        let why = match doc.objects.get(&id) {
            _ if Some(id) == encrypt => continue,
            None => match *entry {
                // Byte 0 is `%PDF-`, so a row in use at offset 0 names no object and a reference
                // to it is null (PDF 32000-1 §7.3.10), as qpdf and pdf.js read it. Quartz
                // PDFContext writes such rows for objects it numbered and never wrote.
                XrefEntry::Normal { offset: 0, .. } => continue,
                // Only when the stream itself is gone: one that loaded without this object was
                // decoded, so its size is not the cause.
                XrefEntry::Compressed { container, .. }
                    if !doc.objects.contains_key(&(container, 0)) =>
                {
                    format!(
                        "is stored in object stream {container}, which did not load: it is \
                         malformed, or decodes to more than {} bytes",
                        crate::budget::MAX_DECODED_BYTES
                    )
                }
                // `lopdf` drops an object stream it cannot decode, itself included.
                _ if holds_objects(doc, number) => format!(
                    "is an object stream the cross-reference table stores objects in, and did not \
                     load: it is malformed, or decodes to more than {} bytes",
                    crate::budget::MAX_DECODED_BYTES
                ),
                _ => "is in use in the cross-reference table and did not load".into(),
            },
            Some(lopdf::Object::Stream(s))
                if s.start_position.is_some_and(|at| {
                    // `lopdf` parsed an encrypted file's object from a copy that starts at its
                    // offset, so `at` counts from there.
                    let copied = match *entry {
                        XrefEntry::Normal { offset, .. } if doc.encryption_state.is_some() => {
                            offset as usize
                        }
                        _ => 0,
                    };
                    let end = copied + at + s.content.len();
                    after(bytes, eol(bytes, end).unwrap_or(end), b"endstream").is_none()
                }) =>
            {
                "is a stream whose /Length does not resolve to where its data ends, so its data is \
                 not known"
                    .into()
            }
            _ => continue,
        };
        return Some((id, why));
    }
    None
}

/// Whether the cross-reference table stores any object inside object `number`, an object stream.
fn holds_objects(doc: &lopdf::Document, number: u32) -> bool {
    doc.reference_table.entries.values().any(|entry| {
        matches!(*entry, lopdf::xref::XrefEntry::Compressed { container, .. } if container == number)
    })
}

/// The first object the file writes as a stream that `lopdf` loaded as its bare dictionary.
///
/// `lopdf`'s stream parser fails when the data does not end at `endstream` where `/Length` says
/// it does, or when the `stream` keyword is malformed, and its dictionary alternative then
/// succeeds, `endobj` being optional (`parser/mod.rs` of 0.44.0): the object loads without its
/// data, where a renderer that finds `endstream` reads it whole.
fn lost_stream(bytes: &[u8], doc: &lopdf::Document) -> Option<lopdf::ObjectId> {
    use lopdf::xref::XrefEntry;
    doc.reference_table
        .entries
        .iter()
        .find_map(|(&number, entry)| {
            let XrefEntry::Normal { offset, generation } = *entry else {
                return None;
            };
            let id = (number, generation);
            let dictionary = matches!(doc.objects.get(&id), Some(lopdf::Object::Dictionary(_)));
            (dictionary && written_as_stream(bytes, usize::try_from(offset).ok()?)).then_some(id)
        })
}

/// Whether the object at `at` is written `N G obj`, a dictionary, then `stream`, separated as
/// `lopdf` separates them.
fn written_as_stream(bytes: &[u8], at: usize) -> bool {
    use crate::freed::{after, header, space};
    let keyword = || {
        let (_, i) = header(bytes, at)?;
        let i = dictionary_end(bytes, space(bytes, i))?;
        after(bytes, space(bytes, i), b"stream")
    };
    keyword().is_some()
}

/// Where the dictionary or array opening at `i` ends. A string, a hex string or a comment inside it
/// is skipped whole, so a `>>` written inside one decides nothing. `]` and `>>` close either
/// alike. `None` where nothing opens at `i`, or nothing closes it.
pub(crate) fn dictionary_end(bytes: &[u8], mut i: usize) -> Option<usize> {
    use crate::freed::space;
    let opens_or_ends = |c: &u8| matches!(c, b'<' | b'>' | b'[' | b']' | b'(' | b'%');
    let mut depth = 0usize;
    loop {
        let skip = match bytes.get(i..) {
            Some([b'<', b'<', ..]) => {
                depth += 1;
                Some(i + 2)
            }
            Some([b'[', ..]) => {
                depth += 1;
                Some(i + 1)
            }
            Some([b'>', b'>', ..]) => {
                depth = depth.checked_sub(1)?;
                Some(i + 2)
            }
            Some([b']', ..]) => {
                depth = depth.checked_sub(1)?;
                Some(i + 1)
            }
            // Nothing opened at `i`.
            _ if depth == 0 => None,
            Some(rest @ [c, ..]) if !opens_or_ends(c) => {
                let plain = rest.iter().position(opens_or_ends);
                Some(i + plain.unwrap_or(rest.len()))
            }
            Some([b'(', ..]) => literal_string_end(bytes, i),
            Some([b'<', rest @ ..]) => rest.iter().position(|&c| c == b'>').map(|n| i + n + 2),
            // A comment running to the end of the file ends the dictionary nowhere.
            Some([b'%', ..]) => Some(space(bytes, i)).filter(|&j| j > i),
            Some([_, ..]) => Some(i + 1),
            _ => None,
        };
        i = skip?;
        if depth == 0 {
            return Some(i);
        }
    }
}

/// Where the literal string opening at `i` ends: its parentheses balance, except one a backslash
/// escapes (PDF 32000-1 §7.3.4.2).
pub(crate) fn literal_string_end(bytes: &[u8], mut i: usize) -> Option<usize> {
    let mut depth = 0usize;
    loop {
        match bytes.get(i)? {
            b'\\' => i += 2,
            b'(' => {
                depth += 1;
                i += 1;
            }
            b')' => {
                depth -= 1;
                i += 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => i += 1,
        }
    }
}

/// A `/Pages` node's `/Kids`, or a refusal naming the node.
fn kids_of(doc: &lopdf::Document, id: lopdf::ObjectId) -> Result<&[lopdf::Object], EngineError> {
    doc.get_dictionary(id)
        .and_then(|d| d.get_deref(b"Kids", doc))
        .and_then(lopdf::Object::as_array)
        .map(Vec::as_slice)
        .map_err(|e| EngineError::Malformed {
            what: "page tree".into(),
            detail: format!("/Pages {} {} R has no /Kids array: {e}", id.0, id.1),
        })
}

/// Writes a stream's indirect `/Filter` and `/DecodeParms` into its dictionary (decision #111).
/// Either may be an indirect object (PDF 32000-1 §7.3.10), and `lopdf` reads neither through a
/// reference: it decodes a `/Filter` it cannot read as no filter, and a `/DecodeParms` as no
/// parameters, so a CMap stays compressed and a predictor is not undone, unnoticed. A page's
/// content under such a filter was refused.
///
/// A referent is copied onto every stream naming it, so only what a filter can be is copied, or a
/// large one named by many streams would run the process out of memory: a name or key of 32 bytes
/// at most (`DamagedRowsBeforeError`, the longest standard one, has 22), and an array of them or a
/// dictionary of integers and booleans of 8 entries at most (`CCITTFaxDecode`'s parameters, the
/// most a standard filter has, hold 8). Anything else stays as written, and is refused where it is
/// read.
fn resolve_stream_filters(doc: &mut lopdf::Document) {
    use lopdf::Object;
    const MAX_NAME: usize = 32;
    const MAX_ENTRIES: usize = 8;
    let small = |o: &&Object| match o {
        Object::Name(name) => name.len() <= MAX_NAME,
        Object::Dictionary(dict) => {
            dict.len() <= MAX_ENTRIES
                && dict.iter().all(|(key, value)| {
                    key.len() <= MAX_NAME
                        && matches!(value, Object::Integer(_) | Object::Boolean(_))
                })
        }
        _ => false,
    };
    let one = |o: &Object| {
        let (_, o) = doc.dereference(o).ok()?;
        Some(o).filter(small).cloned()
    };
    let direct = |value: &Object| match doc.dereference(value).ok()?.1 {
        Object::Array(items) if items.len() <= MAX_ENTRIES => items
            .iter()
            .map(one)
            .collect::<Option<_>>()
            .map(Object::Array),
        _ => one(value),
    };
    let mut resolved = Vec::new();
    for (id, object) in &doc.objects {
        let Object::Stream(stream) = object else {
            continue;
        };
        for key in [b"Filter".as_slice(), b"DecodeParms"] {
            let Ok(value) = stream.dict.get(key) else {
                continue;
            };
            if let Some(written) = direct(value).filter(|written| written != value) {
                resolved.push((*id, key, written));
            }
        }
    }
    for (id, key, written) in resolved {
        if let Some(Object::Stream(stream)) = doc.objects.get_mut(&id) {
            stream.dict.set(key, written);
        }
    }
}

/// The pages the document's own tree lists, in the tree's order — refusing a tree that is not one.
///
/// `lopdf`'s `get_pages` keeps no visited set: a `/Kids` entry naming an ancestor or naming one
/// page twice yields pages the document does not contain, bounded only by how many objects the
/// file holds; and it skips, without a word, a kid that is neither `/Page` nor `/Pages`, a kid it
/// could not load, and a `/Pages` node beneath 256 pending sibling lists. Each of those is a page
/// count the artifact would state as `complete` while the document says otherwise. For a tree
/// that is a tree, this is the same depth-first order and the same numbering.
fn walk_page_tree(doc: &lopdf::Document) -> Result<Vec<(u32, lopdf::ObjectId)>, EngineError> {
    const MAX_DEPTH: usize = 256;
    let malformed = |detail: String| EngineError::Malformed {
        what: "page tree".into(),
        detail,
    };
    let root = doc
        .catalog()
        .and_then(|c| c.get(b"Pages"))
        .and_then(lopdf::Object::as_reference)
        .map_err(|_| EngineError::MissingPart {
            part: "/Pages".into(),
        })?;
    let mut seen = std::collections::BTreeSet::from([root]);
    let mut pages = Vec::new();
    let mut stack = vec![kids_of(doc, root)?.iter()];
    while let Some(level) = stack.last_mut() {
        let Some(kid) = level.next() else {
            stack.pop();
            continue;
        };
        // A level with no kid left holds no pending sibling. It is dropped before descending, so
        // every level under the top of the stack still holds one.
        let exhausted = level.len() == 0;
        let id = kid
            .as_reference()
            .map_err(|_| malformed("a /Kids entry is not an indirect reference".into()))?;
        if !seen.insert(id) {
            return Err(malformed(format!(
                "object {} {} R is reached twice, so the page tree is not a tree",
                id.0, id.1
            )));
        }
        let dict = doc.get_dictionary(id).map_err(|e| {
            malformed(format!(
                "kid {} {} R did not load as a dictionary: {e}",
                id.0, id.1
            ))
        })?;
        let kind = dict
            .get(b"Type")
            .and_then(lopdf::Object::as_name)
            .map_err(|_| {
                malformed(format!(
                    "kid {} {} R names no /Type, so it is neither /Page nor /Pages",
                    id.0, id.1
                ))
            })?;
        match kind {
            b"Page" => {
                let number = u32::try_from(pages.len() + 1)
                    .map_err(|_| malformed("more pages than a u32 counts".into()))?;
                pages.push((number, id));
            }
            b"Pages" => {
                // `get_pages` skips a `/Pages` node beneath 256 pending sibling lists, and those
                // lists are the levels under this one: the bound counts them, not levels.
                if stack.len() > MAX_DEPTH {
                    return Err(malformed(format!("/Pages nests past {MAX_DEPTH} levels")));
                }
                if exhausted {
                    stack.pop();
                }
                stack.push(kids_of(doc, id)?.iter());
            }
            other => {
                return Err(malformed(format!(
                    "kid {} {} R has /Type /{}, neither /Page nor /Pages",
                    id.0,
                    id.1,
                    String::from_utf8_lossy(other)
                )));
            }
        }
    }
    Ok(pages)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{bench_fixture, conformance_fixture};

    /// **Rows at byte 0 refuse no file, however many** (decision #209). `lopdf` reads the file's
    /// first object for each, whatever number the row gives, and one web file writes 252; 2,000 in
    /// front of an object of 10 KB took 1.3 GB. Where what they read fits, it is counted with the
    /// rest; past that the file is loaded without them.
    #[test]
    fn rows_at_byte_0_past_what_a_file_may_be_read_are_left_out() {
        // Object 4 is an object stream whose index lists one array `held` times.
        let with_rows = |count: usize, held: usize| {
            let mut bytes = b"%PDF-1.7\n1 0 obj\n<< /Type /Catalog /Pages 2 0 R /X [".to_vec();
            bytes.extend(b"0 ".repeat(5_000));
            bytes.extend(b"] >>\nendobj\n");
            let pages = bytes.len();
            bytes.extend(b"2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n");
            let page = bytes.len();
            let object = "3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 9 9] >>\nendobj\n";
            bytes.extend(object.as_bytes());
            let stream = bytes.len();
            let index: String = (0..held).map(|i| format!("{} 0 ", 20_000 + i)).collect();
            let data = format!("{index}[{}]", "0 ".repeat(5_000));
            bytes.extend(
                format!(
                    "4 0 obj\n<< /Type /ObjStm /N {held} /First {} /Length {} >>\nstream\n{data}\n\
                     endstream\nendobj\n",
                    index.len(),
                    data.len()
                )
                .into_bytes(),
            );
            let at = bytes.len();
            let rows = format!(
                "{:010} 00000 n \n{pages:010} 00000 n \n{page:010} 00000 n \n{stream:010} 00000 n \n",
                9
            );
            let zero = "0000000000 00000 n \n".repeat(count);
            let end = 5 + count;
            let table = format!("xref\n0 {end}\n0000000000 65535 f \n{rows}{zero}trailer\n");
            let trailer = format!("<< /Size {end} /Root 1 0 R >>\nstartxref\n{at}\n%%EOF\n");
            bytes.extend(table.into_bytes());
            bytes.extend(trailer.into_bytes());
            bytes
        };
        for (count, kept) in [(20, true), (2_000, false)] {
            let doc = Document::open_bytes(&with_rows(count, 60), &Profile::default());
            let doc = doc.expect("reads");
            assert_eq!(doc.page_count(), 1, "{count}");
            let table = &doc.inner().reference_table;
            assert_eq!(table.get(5).is_some(), kept, "{count}");
        }
        // 120 rows fit and are counted: with the object stream's reads, the file is refused.
        let e = Document::open_bytes(&with_rows(120, 60), &Profile::default()).expect_err("120");
        assert!(matches!(e, EngineError::ResourceLimit { .. }), "{e}");
    }

    /// **A name is read in time that grows with the file**, whatever comments stand behind it.
    /// Each shape took minutes where each name read on to the end of the comments.
    #[test]
    fn names_in_comments_are_read_once() {
        for shape in ["/Length%", "/W%", "%/Length\n", "%/W\n"] {
            let lengths = scan_names(format!("{}\n5 0 R", shape.repeat(200_000)).as_bytes());
            let last = lengths
                .expect("no /W entry")
                .into_iter()
                .collect::<Vec<_>>();
            assert_eq!(last.is_empty(), shape.contains('W'), "{shape}");
        }
        let names = "%/W".repeat(50_000);
        let staged = format!("/W{names}\n[1 {names}\n2 {names}\n9999999]");
        assert!(scan_names(staged.as_bytes()).is_err());
    }

    /// **Whether an object is written as a stream is read past its dictionary's strings,
    /// hex strings and comments**, so a `>>` or a `stream` inside one decides
    /// nothing.
    #[test]
    fn a_stream_is_told_from_a_dictionary_past_what_its_dictionary_holds() {
        let stream = |object: &str| written_as_stream(object.as_bytes(), 0);
        assert!(stream(
            "5 0 obj\n<< /Length 4 >>\nstream\nABCD\nendstream\nendobj"
        ));
        assert!(stream(
            "5 0 obj << /A << /B (x \\) >> stream) >> /C <3E3E> % >> \n >> % c\nstream\n"
        ));
        assert!(stream("5 0 obj << /C <41>>>\nstream\n"));
        assert!(!stream("5 0 obj << /A (x >> stream) >>\nendobj"));
        assert!(!stream("5 0 obj << /A <<>> >> endobj stream"));
        assert!(!stream("5 0 obj << /A 1 % to the end"));
        assert!(!stream("5 0 obj [ 1 2 ] endobj"));
    }

    /// **A poisoned font cache is still a usable font cache.**
    ///
    /// These two accessors carried `.expect("font cache lock is never poisoned")` until v2-S15.
    /// Nothing enforced that invariant, and the consequence of it breaking was disproportionate:
    /// one panic while the lock is held poisons it for the life of the `Document`, so under
    /// `panic = "unwind"` every LATER page panics inside the cache rather than wherever the real
    /// fault was.
    ///
    /// The poison here is induced the only way it can be — a panic while a guard is live, caught
    /// so the test itself survives. What is asserted is that the reads and writes afterwards work
    /// normally, because the cache is a memo of re-derivable data and poison tells it nothing.
    #[test]
    fn a_poisoned_font_cache_still_reads_and_writes() {
        let bytes = conformance_fixture("synthetic/simple-text/document.pdf");
        let doc = Document::open_bytes(&bytes, &Profile::default()).expect("opens");

        // Poison it: panic with the guard held.
        let poisoned = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _guard = doc.font_cache.lock().expect("first lock is clean");
            panic!("induced, to poison the cache");
        }));
        assert!(poisoned.is_err(), "the induced panic must have happened");
        assert!(
            doc.font_cache.is_poisoned(),
            "the cache must actually be poisoned, or this test proves nothing"
        );

        // A read must be a miss rather than a panic. Before v2-S15 this line aborted.
        assert!(
            doc.cached_font((7, 0), "F1").is_none(),
            "a miss on a poisoned cache is a miss, not a panic"
        );

        // And the real path — extraction loads and caches every font this document uses, so it
        // goes through both accessors. Asserting the artifact rather than the accessors is what
        // makes this a test of the engine surviving poison rather than of two one-line helpers.
        let artifact = crate::extract::extract(&doc, &Profile::default())
            .expect("a poisoned font cache must not fail an extract");
        assert!(
            !artifact.pages.is_empty(),
            "the extract must still produce pages"
        );
    }

    #[test]
    fn a_non_pdf_is_unsupported_not_malformed() {
        let e = Document::open_bytes(b"not a pdf\n", &Profile::default()).unwrap_err();
        assert_eq!(e.code(), "unsupported");
    }

    #[test]
    fn an_encrypted_document_is_encrypted_not_empty() {
        // The load succeeds and reports zero pages. Without the explicit check this would look
        // like a valid empty document.
        let bytes = conformance_fixture("failure/password-protected/document.pdf");
        let e = Document::open_bytes(&bytes, &Profile::default()).unwrap_err();
        assert_eq!(
            e.code(),
            "encrypted",
            "a locked document must never arrive as anything else; got {e}"
        );
    }

    /// **The v0.1 decision, on the fixture that forced it** (`docs/01-CONTRACT.md` §12).
    ///
    /// Through v0 this document exited 2: 19-byte xref entries where PDF 32000-1 §7.5.4 requires
    /// 20. v0.1 repairs that one class, so it now opens — and says so.
    #[test]
    fn the_known_hostile_xref_fixture_is_repaired_and_declares_it() {
        let bytes = conformance_fixture("synthetic/table-regular-grid/document.pdf");
        let doc = Document::open_bytes(&bytes, &Profile::default()).expect("v0.1 repairs this");

        assert_eq!(
            doc.xref_entries_padded(),
            Some(6),
            "the repair must be visible on the handle, or no artifact can declare it"
        );
        assert_eq!(doc.page_count(), 1);

        // The artifact binds to the file on disk, not to the repaired bytes. A digest over the
        // repaired copy would match nothing a caller holds.
        assert_eq!(
            doc.source_sha256().hex(),
            ethos_parser_core::sha256_hex_bytes(&bytes),
            "the source digest is over the ORIGINAL bytes"
        );
        assert_eq!(doc.byte_len(), bytes.len());
    }

    /// The repair is a knob, and turning it off restores v0's refusal exactly.
    #[test]
    fn a_profile_that_refuses_still_refuses() {
        let bytes = conformance_fixture("synthetic/table-regular-grid/document.pdf");
        let profile = Profile {
            xref_repair: ethos_parser_core::XrefRepair::Refuse,
            ..Profile::default()
        };
        let e = Document::open_bytes(&bytes, &profile).unwrap_err();
        assert_eq!(e.code(), "malformed", "got {e}");
    }

    /// A document with a *different* malformation is still refused, repair enabled or not.
    ///
    /// The whole risk of a repair is that it grows into general recovery. This is the test that
    /// says it did not: `corrupt-header-valid` fails for a reason that is not a 19-byte xref
    /// table, and the repair leaves it exactly as refused as before.
    #[test]
    fn a_different_malformation_is_not_swept_up_by_the_repair() {
        let bytes = conformance_fixture("failure/corrupt-header-valid/document.pdf");
        let e = Document::open_bytes(&bytes, &Profile::default()).unwrap_err();
        assert_eq!(e.code(), "malformed", "got {e}");
    }

    /// An encrypted document never reaches the repair.
    #[test]
    fn an_encrypted_document_is_never_repaired() {
        let bytes = conformance_fixture("failure/password-protected/document.pdf");
        let e = Document::open_bytes(&bytes, &Profile::default()).unwrap_err();
        assert_eq!(
            e.code(),
            "encrypted",
            "encryption is answered before any repair is considered; got {e}"
        );
    }

    #[test]
    fn a_corrupt_xref_is_malformed() {
        let bytes = conformance_fixture("failure/corrupt-header-valid/document.pdf");
        let e = Document::open_bytes(&bytes, &Profile::default()).unwrap_err();
        assert_eq!(e.code(), "malformed", "got {e}");
    }

    #[test]
    fn every_open_failure_mode_is_distinguishable() {
        // The LiteParse defect, asserted directly: these must not collapse to one signal.
        let cases = [
            (
                "not a pdf",
                Document::open_bytes(b"not a pdf\n", &Profile::default()),
            ),
            (
                "encrypted",
                Document::open_bytes(
                    &conformance_fixture("failure/password-protected/document.pdf"),
                    &Profile::default(),
                ),
            ),
            (
                "malformed",
                Document::open_bytes(
                    &conformance_fixture("failure/corrupt-header-valid/document.pdf"),
                    &Profile::default(),
                ),
            ),
        ];
        let codes: Vec<&str> = cases
            .iter()
            .map(|(label, r)| {
                r.as_ref()
                    .err()
                    .unwrap_or_else(|| panic!("{label} should fail"))
                    .code()
            })
            .collect();
        let mut unique = codes.clone();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(unique.len(), codes.len(), "codes collapsed: {codes:?}");
    }

    #[test]
    fn pages_are_one_based_from_the_boundary() {
        let bytes = conformance_fixture("synthetic/two-lines/document.pdf");
        let doc = Document::open_bytes(&bytes, &Profile::default()).unwrap();
        assert_eq!(doc.page_count(), 1);
        assert_eq!(
            doc.pages()[0].0,
            1,
            "the first page is page 1, never page 0"
        );

        let bytes = bench_fixture("nist-sp-800-63b.pdf");
        let doc = Document::open_bytes(&bytes, &Profile::default()).unwrap();
        assert_eq!(doc.page_count(), 80);
        assert_eq!(doc.pages()[0].0, 1);
        assert_eq!(doc.pages().last().unwrap().0, 80);
    }

    #[test]
    fn the_source_digest_binds_to_the_exact_bytes() {
        let bytes = conformance_fixture("synthetic/simple-text/document.pdf");
        let doc = Document::open_bytes(&bytes, &Profile::default()).unwrap();
        assert_eq!(
            doc.source_sha256().hex(),
            ethos_parser_core::sha256_hex_bytes(&bytes)
        );
        assert_eq!(doc.byte_len(), bytes.len());
    }
}
