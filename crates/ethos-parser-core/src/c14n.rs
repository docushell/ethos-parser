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

//! c14n v1 — the one canonical JSON serialization (`docs/01-CONTRACT.md` §4).
//!
//! A clean-room implementation of the same contract Ethos implements, so the two produce
//! byte-identical output for the same value. The parity vectors in this module's tests are
//! Ethos's own committed vectors, independently re-derived from the Python reference in
//! `ethos/docs/determinism-contract.md` §2.
//!
//! Note what that does and does not buy: these vectors catch drift **on this side**. Ethos
//! changing its implementation would not fail anything here — it would fail Ethos's own copy of
//! the same vectors, which is where it belongs. The M6 oracle test is what actually compares
//! the two systems at runtime.
//!
//! Properties, all tested below:
//!
//! - UTF-8, no whitespace between tokens
//! - object keys sorted by Unicode code point, **explicitly at write time**
//! - minimal escaping; no Unicode normalization
//! - integers only — any non-integer number is a hard error
//! - `|n| ≤ 2^53 − 1`
//! - idempotent: `c14n(parse(c14n(v))) == c14n(v)`
//!
//! No other module in this workspace hand-rolls output JSON. One serializer means one place
//! where byte identity can break.

use serde_json::Value;
use sha2::{Digest, Sha256};

pub use crate::geom::MAX_SAFE_INT;

/// A value could not be canonicalized.
///
/// Carries a deterministic message: the same offending value produces the same text, so a
/// failure is reproducible from the message alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct C14nError {
    message: String,
}

impl C14nError {
    /// Construct with a deterministic message.
    ///
    /// Public so callers that canonicalize their own values (for example [`crate::Profile`])
    /// can report a serialization failure in the same currency, rather than unwrapping and
    /// turning a contract violation into a panic.
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }

    /// The deterministic failure message.
    pub fn message(&self) -> &str {
        &self.message
    }
}

impl core::fmt::Display for C14nError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for C14nError {}

fn err(message: &str) -> C14nError {
    C14nError {
        message: message.to_string(),
    }
}

/// Serialize a JSON value to canonical bytes.
///
/// Object keys are sorted **explicitly here**, never by relying on the map's own iteration
/// order. That is not defensive style, it is a specific hazard: `serde_json`'s `preserve_order`
/// feature is additive, so any crate anywhere in the final dependency graph enabling it would
/// switch `Map` to insertion order and silently change every fingerprint this crate produces.
/// Sorting at write time makes the output correct under either map flavour, and
/// `tests/preserve_order.rs` builds the whole workspace with that feature forced on to prove it.
///
/// # Errors
///
/// Returns [`C14nError`] if the value contains a non-integer number, or an integer whose
/// magnitude exceeds [`MAX_SAFE_INT`].
pub fn c14n_bytes(value: &Value) -> Result<Vec<u8>, C14nError> {
    let mut out = Vec::with_capacity(256);
    write_value(value, &mut out)?;
    Ok(out)
}

fn write_value(value: &Value, out: &mut Vec<u8>) -> Result<(), C14nError> {
    match value {
        Value::Null => out.extend_from_slice(b"null"),
        Value::Bool(true) => out.extend_from_slice(b"true"),
        Value::Bool(false) => out.extend_from_slice(b"false"),
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                // `unsigned_abs`, not `abs`: `i64::MIN.abs()` overflows — it panics in debug and
                // wraps in release, where the wrapped value would slip past a naive range check.
                if i.unsigned_abs() > MAX_SAFE_INT as u64 {
                    return Err(err("integer exceeds 2^53-1 in canonical value"));
                }
                out.extend_from_slice(i.to_string().as_bytes());
            } else if let Some(u) = n.as_u64() {
                if u > MAX_SAFE_INT as u64 {
                    return Err(err("integer exceeds 2^53-1 in canonical value"));
                }
                out.extend_from_slice(u.to_string().as_bytes());
            } else {
                return Err(err("non-integer number in canonical value"));
            }
        }
        Value::String(s) => write_string(s, out),
        Value::Array(items) => {
            out.push(b'[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(b',');
                }
                write_value(item, out)?;
            }
            out.push(b']');
        }
        Value::Object(map) => {
            out.push(b'{');
            let mut entries: Vec<(&String, &Value)> = map.iter().collect();
            // String `Ord` is Unicode code point order — exactly the contract sort.
            entries.sort_unstable_by(|a, b| a.0.cmp(b.0));
            for (i, (k, v)) in entries.into_iter().enumerate() {
                if i > 0 {
                    out.push(b',');
                }
                write_string(k, out);
                out.push(b':');
                write_value(v, out)?;
            }
            out.push(b'}');
        }
    }
    Ok(())
}

/// Minimal escaping. Non-ASCII is emitted literally and never normalized: extracted text is
/// evidence, and NFC-folding it would silently change bytes a citation may quote.
fn write_string(s: &str, out: &mut Vec<u8>) {
    let bytes = s.as_bytes();
    out.reserve(bytes.len() + 2);
    out.push(b'"');
    // Nearly every string and key needs no escape and is copied whole. The fold has no early exit,
    // so the check is not a branch per byte.
    let escapes = bytes.iter().fold(false, |found, &b| {
        found | (b < 0x20) | (b == b'"') | (b == b'\\')
    });
    if !escapes {
        out.extend_from_slice(bytes);
        out.push(b'"');
        return;
    }
    // Byte-wise: every byte of a multi-byte UTF-8 sequence is >= 0x80, so the only bytes that need
    // escaping are the ASCII ones below, and everything between two of them is copied as one run.
    let mut run = 0;
    for (i, &b) in bytes.iter().enumerate() {
        let short: &[u8] = match b {
            b'"' => b"\\\"",
            b'\\' => b"\\\\",
            0x08 => b"\\b",
            b'\t' => b"\\t",
            b'\n' => b"\\n",
            0x0C => b"\\f",
            b'\r' => b"\\r",
            0x00..=0x1F => b"",
            _ => continue,
        };
        out.extend_from_slice(&bytes[run..i]);
        if short.is_empty() {
            const HEX: &[u8; 16] = b"0123456789abcdef";
            out.extend_from_slice(b"\\u00");
            out.push(HEX[usize::from(b >> 4)]);
            out.push(HEX[usize::from(b & 0x0F)]);
        } else {
            out.extend_from_slice(short);
        }
        run = i + 1;
    }
    out.extend_from_slice(&bytes[run..]);
    out.push(b'"');
}

/// Lowercase hex sha256 over the canonical bytes of `value`.
///
/// # Errors
///
/// Propagates [`C14nError`] from [`c14n_bytes`].
pub fn sha256_hex(value: &Value) -> Result<String, C14nError> {
    Ok(hex(&Sha256::digest(c14n_bytes(value)?)))
}

/// Canonical bytes of any serializable value, streamed straight to sorted-key
/// output with no intermediate `serde_json::Value` tree.
///
/// This exists for the emit path. `c14n_bytes(&serde_json::to_value(v)?)` builds
/// the whole artifact as a `Value` DOM — a `BTreeMap` insert and a key `String`
/// per field, per node — before a single byte is written, which made
/// serialization the dominant cost of extraction on large documents. This
/// function produces **byte-identical** output (an equivalence property test
/// below feeds both paths the same values), including byte-identical refusal
/// messages for non-integer and out-of-range numbers: the contract is c14n v1
/// either way, this is only a cheaper route to it.
///
/// Objects still sort at write time, by the raw key string exactly as
/// [`c14n_bytes`] sorts, so the `preserve_order` hazard documented there cannot
/// reach this path either — entry order from the serialized type never survives.
///
/// # Errors
///
/// The refusals of [`c14n_bytes`] — non-integer numbers and integers whose
/// magnitude exceeds [`MAX_SAFE_INT`] — plus three cases where this route is
/// deliberately STRICTER than `to_value` would have been, all unreachable from
/// the workspace's serialized types today and each a fail-closed answer to a
/// hazard `to_value` papers over: a non-string map key (`to_value` stringifies
/// `1` into `"1"` — an invented key name), a NaN or infinity (`to_value`
/// silently emits `null` — a value the type never held), and a duplicate key
/// from a colliding `#[serde(flatten)]` (`to_value` keeps whichever came last —
/// a field silently dropped).
pub fn canonical_bytes_of<T: serde::Serialize + ?Sized>(value: &T) -> Result<Vec<u8>, C14nError> {
    let mut out = Vec::with_capacity(256);
    canonical_bytes_into(value, &mut out)?;
    Ok(out)
}

/// Canonical bytes of a value, APPENDED to a caller's buffer.
///
/// The buffer is the whole point: [`canonical_bytes_of`] allocates one per call, and a caller
/// canonicalizing a million values one at a time — the fingerprint's node walk — wants one
/// allocation reused rather than a million. The caller clears between values.
pub(crate) fn canonical_bytes_into<T: serde::Serialize + ?Sized>(
    value: &T,
    out: &mut Vec<u8>,
) -> Result<(), C14nError> {
    canonical_bytes_with(value, out, &mut Work::default())
}

/// [`canonical_bytes_into`] with the caller's [`Work`], so a caller canonicalizing many values
/// reuses one set of working buffers.
fn canonical_bytes_with<T: serde::Serialize + ?Sized>(
    value: &T,
    out: &mut Vec<u8>,
    work: &mut Work,
) -> Result<(), C14nError> {
    work.members.clear();
    value
        .serialize(CanonicalSerializer { out, work })
        .map_err(|e| e.0)
}

/// Working memory for one canonicalization, shared by every object inside it.
///
/// An object's members are written straight into the output in the order serde hands them over,
/// each as `"key":value`, and recorded here as a span; the object's `finish` then puts the spans
/// in key order in place. `members` is a stack: an open object owns `members[base..]`, and a nested
/// object pushes above it and truncates back before its parent resumes.
#[derive(Default)]
struct Work {
    members: Vec<Member>,
    order: Vec<usize>,
    offsets: Vec<usize>,
    moved: Vec<u8>,
}

struct Member {
    /// The raw key, for the sort: escaped bytes do not order like code points.
    key: std::borrow::Cow<'static, str>,
    /// `out[start..end]` is `"key":value`, without a separator.
    start: usize,
    end: usize,
}

/// A sink that hashes what it is given and keeps none of it.
///
/// The fingerprint is defined over a payload's canonical bytes, and MATERIALIZING them to hash them
/// is what made `verify_fingerprint` cost the payload's size in memory — 805 MiB on the largest gate
/// document — and more than half the wall clock of every command that loads a representation.
/// Hashing as a stream is the same digest without the copy.
pub(crate) struct Sha256Sink {
    hasher: Sha256,
    /// Whether long arrays are canonicalized on the thread pool. Off for a record read back,
    /// whose process has woken no pool: each thread it wakes holds allocator space of its own,
    /// about 2.6 MiB a thread measured, on the path where a large document peaks highest.
    parallel: bool,
    /// Bytes written but not yet hashed. Never the whole payload: it is drained whenever it fills.
    buf: Vec<u8>,
    work: Work,
}

/// How much the sink accumulates before hashing.
///
/// Values are serialized STRAIGHT INTO `buf` and hashed a block at a time, so the payload's
/// canonical bytes exist only a block at a time. An earlier version serialized each node into a
/// scratch buffer and copied it in; that copy was 805 MB on the largest gate document.
const SINK_BLOCK: usize = 64 * 1024;

/// Where a payload's canonical bytes go, member by member: [`Sha256Sink`] hashes them,
/// [`IoSink`] writes them. One member walk serves both, so the print cannot disagree with the
/// fingerprint on order.
pub(crate) trait CanonicalWriter {
    /// Write literal bytes — a key, a brace, a comma.
    fn push(&mut self, bytes: &[u8]);

    /// Write a value's canonical bytes.
    fn canonical<T: serde::Serialize + ?Sized>(&mut self, value: &T) -> Result<(), C14nError>;

    /// Write an array's elements — what its own serialization writes between the brackets: each
    /// element canonicalized alone, a comma between two. Long arrays are canonicalized in parallel
    /// chunks and written in their order, so the bytes are the serial walk's on every thread count.
    fn elements<T: serde::Serialize + Sync>(&mut self, items: &[T]) -> Result<(), C14nError>;
}

/// Elements per parallel chunk. Below one chunk the walk is serial, so a small document never
/// waits on a thread.
const ELEMENT_CHUNK: usize = 1024;

/// Whether [`CanonicalWriter::elements`] canonicalizes `len` elements on the thread pool rather
/// than on the caller's thread.
pub(crate) fn walks_in_parallel(len: usize) -> bool {
    len > ELEMENT_CHUNK
}

/// Chunks canonicalized per thread before they are handed on in order: a window holds this many
/// per thread, and a writer that keeps nothing ([`Sha256Sink`], [`IoSink`]) holds two windows at
/// once, the one it writes and the next: four chunks per thread in all. The bytes do not depend on
/// it.
const ELEMENT_WINDOW: usize = 2;

/// [`CanonicalWriter::elements`]' walk: `items` canonicalized in chunks, comma-separated, each
/// chunk's bytes given to `emit` in order. The first error in element order is the one returned,
/// whichever chunk finished first. The pool fills the next window while this thread gives the one
/// before it to `emit`, so a serial hash or write overlaps the parallel fill. Each window's chunks
/// are written into one of two sets of buffers this walk keeps and reuses in turn: freed on the
/// threads that filled them, they would not serve the caller's next allocation, and memory is spent
/// by allocating (`docs/measurements/memory-ceiling/` §9).
///
/// `emit` returns whether to go on: a writer that has failed stops the walk, and the window filled
/// meanwhile is never written.
fn par_elements<T: serde::Serialize + Sync>(
    items: &[T],
    mut emit: impl FnMut(&[u8]) -> bool,
) -> Result<(), C14nError> {
    use rayon::prelude::*;
    let fill = |first: usize, chunk: &[T], (out, work): &mut (Vec<u8>, Work)| {
        out.clear();
        for (i, item) in chunk.iter().enumerate() {
            if first + i > 0 {
                out.push(b',');
            }
            canonical_bytes_with(item, out, work)?;
        }
        Ok::<(), C14nError>(())
    };
    if !walks_in_parallel(items.len()) {
        let mut one = (Vec::new(), Work::default());
        fill(0, items, &mut one)?;
        emit(&one.0);
        return Ok(());
    }
    let chunks = ELEMENT_WINDOW * rayon::current_num_threads().max(1);
    let span = ELEMENT_CHUNK * chunks;
    let fill_window = |w: usize, window: &[T], buffers: &mut Vec<(Vec<u8>, Work)>| {
        let base = w * span;
        window
            .par_chunks(ELEMENT_CHUNK)
            .zip(buffers.par_iter_mut())
            .enumerate()
            .map(|(c, (chunk, buffer))| fill(base + c * ELEMENT_CHUNK, chunk, buffer))
            .collect::<Vec<Result<(), C14nError>>>()
    };
    let mut ready: Vec<(Vec<u8>, Work)> = (0..chunks).map(|_| Default::default()).collect();
    let mut next: Vec<(Vec<u8>, Work)> = (0..chunks).map(|_| Default::default()).collect();
    let mut windows = items.chunks(span).enumerate();
    let Some((w0, first)) = windows.next() else {
        return Ok(());
    };
    let mut filled = fill_window(w0, first, &mut ready);
    loop {
        let upcoming = windows.next();
        let mut next_filled = None;
        let emitted = rayon::in_place_scope(|scope| {
            if let Some((w, window)) = upcoming {
                let next = &mut next;
                let slot = &mut next_filled;
                let fill_window = &fill_window;
                scope.spawn(move |_| *slot = Some(fill_window(w, window, next)));
            }
            for (done, (out, _)) in filled.drain(..).zip(&ready) {
                done?;
                if !emit(out) {
                    return Ok(false);
                }
            }
            Ok::<bool, C14nError>(true)
        });
        if !emitted? {
            return Ok(());
        }
        match next_filled {
            Some(f) => {
                filled = f;
                std::mem::swap(&mut ready, &mut next);
            }
            None => return Ok(()),
        }
    }
}

/// A writer that streams canonical bytes to `w` a block at a time and keeps none of them: the
/// print of a record [`crate::DocumentRepresentation::seal`] minted. The first write error stops
/// further writes and further walking, and is returned by [`Self::finish`].
pub(crate) struct IoSink<'a, W: std::io::Write> {
    w: &'a mut W,
    buf: Vec<u8>,
    work: Work,
    failed: Option<std::io::Error>,
}

impl<'a, W: std::io::Write> IoSink<'a, W> {
    pub(crate) fn new(w: &'a mut W) -> Self {
        Self {
            w,
            buf: Vec::with_capacity(SINK_BLOCK * 2),
            work: Work::default(),
            failed: None,
        }
    }

    fn write(&mut self, bytes: &[u8]) {
        if self.failed.is_none() {
            if let Err(e) = self.w.write_all(bytes) {
                self.failed = Some(e);
            }
        }
    }

    fn drain(&mut self) {
        let buf = std::mem::take(&mut self.buf);
        self.write(&buf);
        self.buf = buf;
        self.buf.clear();
    }

    /// Write what is buffered, and the first write error if there was one.
    pub(crate) fn finish(mut self) -> std::io::Result<()> {
        self.drain();
        self.failed.map_or(Ok(()), Err)
    }
}

impl<W: std::io::Write> CanonicalWriter for IoSink<'_, W> {
    fn push(&mut self, bytes: &[u8]) {
        // A large slice — a payload `seal` kept — is written as it is, never copied in.
        if bytes.len() >= SINK_BLOCK {
            self.drain();
            self.write(bytes);
            return;
        }
        self.buf.extend_from_slice(bytes);
        if self.buf.len() >= SINK_BLOCK {
            self.drain();
        }
    }

    fn canonical<T: serde::Serialize + ?Sized>(&mut self, value: &T) -> Result<(), C14nError> {
        if self.failed.is_some() {
            return Ok(());
        }
        canonical_bytes_with(value, &mut self.buf, &mut self.work)?;
        if self.buf.len() >= SINK_BLOCK {
            self.drain();
        }
        Ok(())
    }

    fn elements<T: serde::Serialize + Sync>(&mut self, items: &[T]) -> Result<(), C14nError> {
        self.drain();
        if self.failed.is_some() {
            return Ok(());
        }
        par_elements(items, |part| {
            self.write(part);
            self.failed.is_none()
        })
    }
}

impl CanonicalWriter for Sha256Sink {
    fn push(&mut self, bytes: &[u8]) {
        self.buf.extend_from_slice(bytes);
        self.drain_if_full();
    }

    /// Serialized directly into the sink's own buffer.
    fn canonical<T: serde::Serialize + ?Sized>(&mut self, value: &T) -> Result<(), C14nError> {
        canonical_bytes_with(value, &mut self.buf, &mut self.work)?;
        self.drain_if_full();
        Ok(())
    }

    fn elements<T: serde::Serialize + Sync>(&mut self, items: &[T]) -> Result<(), C14nError> {
        if !self.parallel {
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    self.push(b",");
                }
                self.canonical(item)?;
            }
            return Ok(());
        }
        self.hasher.update(&self.buf);
        self.buf.clear();
        par_elements(items, |part| {
            self.hasher.update(part);
            true
        })
    }
}

impl Sha256Sink {
    pub(crate) fn new() -> Self {
        Self {
            hasher: Sha256::new(),
            parallel: false,
            buf: Vec::with_capacity(SINK_BLOCK * 2),
            work: Work::default(),
        }
    }

    /// A sink that canonicalizes long arrays on the thread pool: for `seal`, whose process has
    /// usually woken it to extract pages (an office reader or a re-seal wakes it here, at about
    /// 2.6 MiB a thread, against a large payload's bytes not kept).
    /// The digest is the same.
    pub(crate) fn parallel() -> Self {
        Self {
            parallel: true,
            ..Self::new()
        }
    }

    fn drain_if_full(&mut self) {
        if self.buf.len() >= SINK_BLOCK {
            self.hasher.update(&self.buf);
            self.buf.clear();
        }
    }

    /// Lowercase hex of everything written, spelled exactly as [`sha256_hex_bytes`] spells it.
    pub(crate) fn finish(mut self) -> String {
        if !self.buf.is_empty() {
            self.hasher.update(&self.buf);
        }
        hex(&self.hasher.finalize())
    }
}

/// [`C14nError`] wearing serde's error trait, so the serializer can travel
/// through `Serialize` impls.
#[derive(Debug)]
struct SerError(C14nError);

impl core::fmt::Display for SerError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        self.0.fmt(f)
    }
}

impl std::error::Error for SerError {}

impl serde::ser::Error for SerError {
    fn custom<T: core::fmt::Display>(msg: T) -> Self {
        SerError(C14nError::new(msg.to_string()))
    }
}

fn ser_err(message: &str) -> SerError {
    SerError(err(message))
}

/// The decimal digits of `u`, without a heap allocation: the bytes `u.to_string()` would give.
fn write_u64_digits(u: u64, out: &mut Vec<u8>) {
    out.extend_from_slice(u64_digits(u, &mut [0; 20]));
}

/// The decimal digits of `u`, written at the end of `buf`: the bytes `u.to_string()` would give.
pub(crate) fn u64_digits(mut u: u64, buf: &mut [u8; 20]) -> &[u8] {
    let mut i = buf.len();
    loop {
        i -= 1;
        buf[i] = b'0' + (u % 10) as u8;
        u /= 10;
        if u == 0 {
            break;
        }
    }
    &buf[i..]
}

fn write_checked_i64(i: i64, out: &mut Vec<u8>) -> Result<(), SerError> {
    if i.unsigned_abs() > MAX_SAFE_INT as u64 {
        return Err(ser_err("integer exceeds 2^53-1 in canonical value"));
    }
    if i < 0 {
        out.push(b'-');
    }
    write_u64_digits(i.unsigned_abs(), out);
    Ok(())
}

fn write_checked_u64(u: u64, out: &mut Vec<u8>) -> Result<(), SerError> {
    if u > MAX_SAFE_INT as u64 {
        return Err(ser_err("integer exceeds 2^53-1 in canonical value"));
    }
    write_u64_digits(u, out);
    Ok(())
}

struct CanonicalSerializer<'a> {
    out: &'a mut Vec<u8>,
    work: &'a mut Work,
}

/// Streams sequence elements straight into the parent buffer — arrays keep their
/// order, so nothing needs staging.
struct CanonicalSeq<'a> {
    out: &'a mut Vec<u8>,
    work: &'a mut Work,
    first: bool,
}

/// Writes each member into `out` as it arrives and sorts the members in place on end — the
/// map/struct counterpart of [`c14n_bytes`]'s explicit write-time sort. The raw key is kept for
/// the sort because escaped bytes do not order like code points.
struct CanonicalMap<'a> {
    out: &'a mut Vec<u8>,
    work: &'a mut Work,
    /// This object's members are `work.members[base..]`.
    base: usize,
    /// Where this object's members begin in `out`: just after its `{`.
    body: usize,
    pending_key: Option<String>,
    /// A variant wrapper (`{"variant":…}`) already opened in `out`, to close.
    close_variant: bool,
}

impl<'a> CanonicalMap<'a> {
    fn open(out: &'a mut Vec<u8>, work: &'a mut Work, close_variant: bool) -> Self {
        out.push(b'{');
        let body = out.len();
        let base = work.members.len();
        CanonicalMap {
            out,
            work,
            base,
            body,
            pending_key: None,
            close_variant,
        }
    }

    /// Write `"key":value` (after a comma, unless it is the first member) and record its span.
    fn member<T: serde::Serialize + ?Sized>(
        &mut self,
        key: std::borrow::Cow<'static, str>,
        value: &T,
    ) -> Result<(), SerError> {
        if self.work.members.len() > self.base {
            self.out.push(b',');
        }
        let start = self.out.len();
        write_string(&key, self.out);
        self.out.push(b':');
        value.serialize(CanonicalSerializer {
            out: &mut *self.out,
            work: &mut *self.work,
        })?;
        let end = self.out.len();
        self.work.members.push(Member { key, start, end });
        Ok(())
    }

    fn finish(self) -> Result<(), SerError> {
        let Work {
            members,
            order,
            offsets,
            moved,
        } = &mut *self.work;
        let mine = &members[self.base..];
        // Already strictly in key order — the common case for maps, and every struct whose fields
        // are declared sorted — means the bytes in `out` are already the canonical bytes.
        if !mine.windows(2).all(|pair| pair[0].key < pair[1].key) {
            order.clear();
            order.extend(0..mine.len());
            order.sort_unstable_by(|&a, &b| mine[a].key.cmp(&mine[b].key));
            // Refused, not collapsed: a `#[serde(flatten)]` whose inner and outer
            // fields collide reaches a streaming serializer as two entries under one
            // key. Emitting both would be invalid canonical JSON (idempotence breaks);
            // silently keeping one — the `to_value` route's last-wins behavior — would
            // drop a field no one decided to drop.
            if let Some(pair) = order
                .windows(2)
                .find(|pair| mine[pair[0]].key == mine[pair[1]].key)
            {
                return Err(SerError(C14nError::new(format!(
                    "duplicate key \"{}\" in canonical value",
                    mine[pair[0]].key
                ))));
            }
            // Permute the spans in place. The body's length cannot change: the same spans, the
            // same number of commas. The largest span is moved once within `out` — on a
            // representation payload that is `nodes`, 99.9% of it, so it is never copied out —
            // and every other span goes through `moved` and back.
            let len = |m: &Member| m.end - m.start;
            let big = (0..mine.len())
                .max_by_key(|&i| len(&mine[i]))
                .expect("an object out of order has members");
            moved.clear();
            offsets.clear();
            offsets.resize(mine.len(), 0);
            for (i, m) in mine.iter().enumerate() {
                if i != big {
                    offsets[i] = moved.len();
                    moved.extend_from_slice(&self.out[m.start..m.end]);
                }
            }
            let mut at = self.body;
            for &i in order.iter() {
                if i == big {
                    break;
                }
                at += len(&mine[i]) + 1;
            }
            self.out.copy_within(mine[big].start..mine[big].end, at);
            let mut w = self.body;
            for (k, &i) in order.iter().enumerate() {
                if k > 0 {
                    self.out[w] = b',';
                    w += 1;
                }
                let n = len(&mine[i]);
                if i != big {
                    self.out[w..w + n].copy_from_slice(&moved[offsets[i]..offsets[i] + n]);
                }
                w += n;
            }
            debug_assert_eq!(w, self.out.len());
        }
        members.truncate(self.base);
        self.out.push(b'}');
        if self.close_variant {
            self.out.push(b'}');
        }
        Ok(())
    }
}

/// Accepts strings (and the shapes that ARE strings: chars, unit variants,
/// `Display`-serialized newtypes) as object keys, and refuses everything else.
/// That is stricter than `serde_json`, which stringifies bool and integer keys —
/// `{1: …}` becoming `{"1": …}` is an invented key name, and inventing what goes
/// on the wire is what this module exists to prevent. No serialized type in the
/// workspace carries a non-string-keyed map, so the refusal is a tripwire, not a
/// behavior change.
struct KeySerializer;

impl serde::Serializer for KeySerializer {
    type Ok = String;
    type Error = SerError;
    type SerializeSeq = serde::ser::Impossible<String, SerError>;
    type SerializeTuple = serde::ser::Impossible<String, SerError>;
    type SerializeTupleStruct = serde::ser::Impossible<String, SerError>;
    type SerializeTupleVariant = serde::ser::Impossible<String, SerError>;
    type SerializeMap = serde::ser::Impossible<String, SerError>;
    type SerializeStruct = serde::ser::Impossible<String, SerError>;
    type SerializeStructVariant = serde::ser::Impossible<String, SerError>;

    fn serialize_str(self, v: &str) -> Result<String, SerError> {
        Ok(v.to_string())
    }
    fn serialize_char(self, v: char) -> Result<String, SerError> {
        Ok(v.to_string())
    }
    fn serialize_unit_variant(
        self,
        _: &'static str,
        _: u32,
        variant: &'static str,
    ) -> Result<String, SerError> {
        Ok(variant.to_string())
    }
    fn serialize_newtype_struct<T: serde::Serialize + ?Sized>(
        self,
        _: &'static str,
        value: &T,
    ) -> Result<String, SerError> {
        value.serialize(self)
    }
    fn collect_str<T: core::fmt::Display + ?Sized>(self, value: &T) -> Result<String, SerError> {
        Ok(value.to_string())
    }

    fn serialize_bool(self, _: bool) -> Result<String, SerError> {
        Err(ser_err("map key must be a string in canonical value"))
    }
    fn serialize_i8(self, _: i8) -> Result<String, SerError> {
        Err(ser_err("map key must be a string in canonical value"))
    }
    fn serialize_i16(self, _: i16) -> Result<String, SerError> {
        Err(ser_err("map key must be a string in canonical value"))
    }
    fn serialize_i32(self, _: i32) -> Result<String, SerError> {
        Err(ser_err("map key must be a string in canonical value"))
    }
    fn serialize_i64(self, _: i64) -> Result<String, SerError> {
        Err(ser_err("map key must be a string in canonical value"))
    }
    fn serialize_u8(self, _: u8) -> Result<String, SerError> {
        Err(ser_err("map key must be a string in canonical value"))
    }
    fn serialize_u16(self, _: u16) -> Result<String, SerError> {
        Err(ser_err("map key must be a string in canonical value"))
    }
    fn serialize_u32(self, _: u32) -> Result<String, SerError> {
        Err(ser_err("map key must be a string in canonical value"))
    }
    fn serialize_u64(self, _: u64) -> Result<String, SerError> {
        Err(ser_err("map key must be a string in canonical value"))
    }
    fn serialize_f32(self, _: f32) -> Result<String, SerError> {
        Err(ser_err("map key must be a string in canonical value"))
    }
    fn serialize_f64(self, _: f64) -> Result<String, SerError> {
        Err(ser_err("map key must be a string in canonical value"))
    }
    fn serialize_bytes(self, _: &[u8]) -> Result<String, SerError> {
        Err(ser_err("map key must be a string in canonical value"))
    }
    fn serialize_none(self) -> Result<String, SerError> {
        Err(ser_err("map key must be a string in canonical value"))
    }
    fn serialize_some<T: serde::Serialize + ?Sized>(self, _: &T) -> Result<String, SerError> {
        Err(ser_err("map key must be a string in canonical value"))
    }
    fn serialize_unit(self) -> Result<String, SerError> {
        Err(ser_err("map key must be a string in canonical value"))
    }
    fn serialize_unit_struct(self, _: &'static str) -> Result<String, SerError> {
        Err(ser_err("map key must be a string in canonical value"))
    }
    fn serialize_newtype_variant<T: serde::Serialize + ?Sized>(
        self,
        _: &'static str,
        _: u32,
        _: &'static str,
        _: &T,
    ) -> Result<String, SerError> {
        Err(ser_err("map key must be a string in canonical value"))
    }
    fn serialize_seq(self, _: Option<usize>) -> Result<Self::SerializeSeq, SerError> {
        Err(ser_err("map key must be a string in canonical value"))
    }
    fn serialize_tuple(self, _: usize) -> Result<Self::SerializeTuple, SerError> {
        Err(ser_err("map key must be a string in canonical value"))
    }
    fn serialize_tuple_struct(
        self,
        _: &'static str,
        _: usize,
    ) -> Result<Self::SerializeTupleStruct, SerError> {
        Err(ser_err("map key must be a string in canonical value"))
    }
    fn serialize_tuple_variant(
        self,
        _: &'static str,
        _: u32,
        _: &'static str,
        _: usize,
    ) -> Result<Self::SerializeTupleVariant, SerError> {
        Err(ser_err("map key must be a string in canonical value"))
    }
    fn serialize_map(self, _: Option<usize>) -> Result<Self::SerializeMap, SerError> {
        Err(ser_err("map key must be a string in canonical value"))
    }
    fn serialize_struct(
        self,
        _: &'static str,
        _: usize,
    ) -> Result<Self::SerializeStruct, SerError> {
        Err(ser_err("map key must be a string in canonical value"))
    }
    fn serialize_struct_variant(
        self,
        _: &'static str,
        _: u32,
        _: &'static str,
        _: usize,
    ) -> Result<Self::SerializeStructVariant, SerError> {
        Err(ser_err("map key must be a string in canonical value"))
    }
}

impl<'a> serde::Serializer for CanonicalSerializer<'a> {
    type Ok = ();
    type Error = SerError;
    type SerializeSeq = CanonicalSeq<'a>;
    type SerializeTuple = CanonicalSeq<'a>;
    type SerializeTupleStruct = CanonicalSeq<'a>;
    type SerializeTupleVariant = CanonicalSeq<'a>;
    type SerializeMap = CanonicalMap<'a>;
    type SerializeStruct = CanonicalMap<'a>;
    type SerializeStructVariant = CanonicalMap<'a>;

    fn serialize_bool(self, v: bool) -> Result<(), SerError> {
        self.out
            .extend_from_slice(if v { b"true" as &[u8] } else { b"false" });
        Ok(())
    }
    fn serialize_i8(self, v: i8) -> Result<(), SerError> {
        write_checked_i64(i64::from(v), self.out)
    }
    fn serialize_i16(self, v: i16) -> Result<(), SerError> {
        write_checked_i64(i64::from(v), self.out)
    }
    fn serialize_i32(self, v: i32) -> Result<(), SerError> {
        write_checked_i64(i64::from(v), self.out)
    }
    fn serialize_i64(self, v: i64) -> Result<(), SerError> {
        write_checked_i64(v, self.out)
    }
    fn serialize_i128(self, v: i128) -> Result<(), SerError> {
        i64::try_from(v)
            .map_err(|_| ser_err("integer exceeds 2^53-1 in canonical value"))
            .and_then(|v| write_checked_i64(v, self.out))
    }
    fn serialize_u8(self, v: u8) -> Result<(), SerError> {
        write_checked_u64(u64::from(v), self.out)
    }
    fn serialize_u16(self, v: u16) -> Result<(), SerError> {
        write_checked_u64(u64::from(v), self.out)
    }
    fn serialize_u32(self, v: u32) -> Result<(), SerError> {
        write_checked_u64(u64::from(v), self.out)
    }
    fn serialize_u64(self, v: u64) -> Result<(), SerError> {
        write_checked_u64(v, self.out)
    }
    fn serialize_u128(self, v: u128) -> Result<(), SerError> {
        u64::try_from(v)
            .map_err(|_| ser_err("integer exceeds 2^53-1 in canonical value"))
            .and_then(|v| write_checked_u64(v, self.out))
    }
    fn serialize_f32(self, _: f32) -> Result<(), SerError> {
        Err(ser_err("non-integer number in canonical value"))
    }
    fn serialize_f64(self, _: f64) -> Result<(), SerError> {
        Err(ser_err("non-integer number in canonical value"))
    }
    fn serialize_char(self, v: char) -> Result<(), SerError> {
        let mut buf = [0u8; 4];
        write_string(v.encode_utf8(&mut buf), self.out);
        Ok(())
    }
    fn serialize_str(self, v: &str) -> Result<(), SerError> {
        write_string(v, self.out);
        Ok(())
    }
    fn serialize_bytes(self, v: &[u8]) -> Result<(), SerError> {
        // What `to_value` does with bytes: an array of integers.
        self.out.push(b'[');
        for (i, byte) in v.iter().enumerate() {
            if i > 0 {
                self.out.push(b',');
            }
            write_u64_digits(u64::from(*byte), self.out);
        }
        self.out.push(b']');
        Ok(())
    }
    fn serialize_none(self) -> Result<(), SerError> {
        self.out.extend_from_slice(b"null");
        Ok(())
    }
    fn serialize_some<T: serde::Serialize + ?Sized>(self, value: &T) -> Result<(), SerError> {
        value.serialize(self)
    }
    fn serialize_unit(self) -> Result<(), SerError> {
        self.out.extend_from_slice(b"null");
        Ok(())
    }
    fn serialize_unit_struct(self, _: &'static str) -> Result<(), SerError> {
        self.out.extend_from_slice(b"null");
        Ok(())
    }
    fn serialize_unit_variant(
        self,
        _: &'static str,
        _: u32,
        variant: &'static str,
    ) -> Result<(), SerError> {
        write_string(variant, self.out);
        Ok(())
    }
    fn serialize_newtype_struct<T: serde::Serialize + ?Sized>(
        self,
        _: &'static str,
        value: &T,
    ) -> Result<(), SerError> {
        value.serialize(self)
    }
    fn serialize_newtype_variant<T: serde::Serialize + ?Sized>(
        self,
        _: &'static str,
        _: u32,
        variant: &'static str,
        value: &T,
    ) -> Result<(), SerError> {
        self.out.push(b'{');
        write_string(variant, self.out);
        self.out.push(b':');
        value.serialize(CanonicalSerializer {
            out: &mut *self.out,
            work: self.work,
        })?;
        self.out.push(b'}');
        Ok(())
    }
    fn serialize_seq(self, _: Option<usize>) -> Result<Self::SerializeSeq, SerError> {
        self.out.push(b'[');
        Ok(CanonicalSeq {
            out: self.out,
            work: self.work,
            first: true,
        })
    }
    fn serialize_tuple(self, len: usize) -> Result<Self::SerializeTuple, SerError> {
        self.serialize_seq(Some(len))
    }
    fn serialize_tuple_struct(
        self,
        _: &'static str,
        len: usize,
    ) -> Result<Self::SerializeTupleStruct, SerError> {
        self.serialize_seq(Some(len))
    }
    fn serialize_tuple_variant(
        self,
        _: &'static str,
        _: u32,
        variant: &'static str,
        _: usize,
    ) -> Result<Self::SerializeTupleVariant, SerError> {
        self.out.push(b'{');
        write_string(variant, self.out);
        self.out.extend_from_slice(b":[");
        Ok(CanonicalSeq {
            out: self.out,
            work: self.work,
            first: true,
        })
    }
    fn serialize_map(self, _: Option<usize>) -> Result<Self::SerializeMap, SerError> {
        Ok(CanonicalMap::open(self.out, self.work, false))
    }
    fn serialize_struct(
        self,
        _: &'static str,
        _: usize,
    ) -> Result<Self::SerializeStruct, SerError> {
        Ok(CanonicalMap::open(self.out, self.work, false))
    }
    fn serialize_struct_variant(
        self,
        _: &'static str,
        _: u32,
        variant: &'static str,
        _: usize,
    ) -> Result<Self::SerializeStructVariant, SerError> {
        self.out.push(b'{');
        write_string(variant, self.out);
        self.out.push(b':');
        Ok(CanonicalMap::open(self.out, self.work, true))
    }
    fn is_human_readable(&self) -> bool {
        // `serde_json` answers true, and types branch on this (hex vs raw bytes);
        // answering false here would change what they hand us.
        true
    }
}

impl serde::ser::SerializeSeq for CanonicalSeq<'_> {
    type Ok = ();
    type Error = SerError;
    fn serialize_element<T: serde::Serialize + ?Sized>(
        &mut self,
        value: &T,
    ) -> Result<(), SerError> {
        if !self.first {
            self.out.push(b',');
        }
        self.first = false;
        value.serialize(CanonicalSerializer {
            out: &mut *self.out,
            work: &mut *self.work,
        })
    }
    fn end(self) -> Result<(), SerError> {
        self.out.push(b']');
        Ok(())
    }
}

impl serde::ser::SerializeTuple for CanonicalSeq<'_> {
    type Ok = ();
    type Error = SerError;
    fn serialize_element<T: serde::Serialize + ?Sized>(
        &mut self,
        value: &T,
    ) -> Result<(), SerError> {
        serde::ser::SerializeSeq::serialize_element(self, value)
    }
    fn end(self) -> Result<(), SerError> {
        serde::ser::SerializeSeq::end(self)
    }
}

impl serde::ser::SerializeTupleStruct for CanonicalSeq<'_> {
    type Ok = ();
    type Error = SerError;
    fn serialize_field<T: serde::Serialize + ?Sized>(&mut self, value: &T) -> Result<(), SerError> {
        serde::ser::SerializeSeq::serialize_element(self, value)
    }
    fn end(self) -> Result<(), SerError> {
        serde::ser::SerializeSeq::end(self)
    }
}

impl serde::ser::SerializeTupleVariant for CanonicalSeq<'_> {
    type Ok = ();
    type Error = SerError;
    fn serialize_field<T: serde::Serialize + ?Sized>(&mut self, value: &T) -> Result<(), SerError> {
        serde::ser::SerializeSeq::serialize_element(self, value)
    }
    fn end(self) -> Result<(), SerError> {
        self.out.extend_from_slice(b"]}");
        Ok(())
    }
}

impl serde::ser::SerializeMap for CanonicalMap<'_> {
    type Ok = ();
    type Error = SerError;
    fn serialize_key<T: serde::Serialize + ?Sized>(&mut self, key: &T) -> Result<(), SerError> {
        self.pending_key = Some(key.serialize(KeySerializer)?);
        Ok(())
    }
    fn serialize_value<T: serde::Serialize + ?Sized>(&mut self, value: &T) -> Result<(), SerError> {
        let key = self
            .pending_key
            .take()
            .ok_or_else(|| ser_err("map value serialized before its key"))?;
        self.member(std::borrow::Cow::Owned(key), value)
    }
    fn end(self) -> Result<(), SerError> {
        self.finish()
    }
}

impl serde::ser::SerializeStruct for CanonicalMap<'_> {
    type Ok = ();
    type Error = SerError;
    fn serialize_field<T: serde::Serialize + ?Sized>(
        &mut self,
        key: &'static str,
        value: &T,
    ) -> Result<(), SerError> {
        self.member(std::borrow::Cow::Borrowed(key), value)
    }
    fn end(self) -> Result<(), SerError> {
        self.finish()
    }
}

impl serde::ser::SerializeStructVariant for CanonicalMap<'_> {
    type Ok = ();
    type Error = SerError;
    fn serialize_field<T: serde::Serialize + ?Sized>(
        &mut self,
        key: &'static str,
        value: &T,
    ) -> Result<(), SerError> {
        serde::ser::SerializeStruct::serialize_field(self, key, value)
    }
    fn end(self) -> Result<(), SerError> {
        self.finish()
    }
}

/// Lowercase hex sha256 over raw bytes, for source-artifact identity.
pub fn sha256_hex_bytes(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

fn hex(digest: &[u8]) -> String {
    use core::fmt::Write as _;
    let mut s = String::with_capacity(digest.len() * 2);
    for b in digest {
        let _ = write!(s, "{b:02x}");
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use serde_json::json;

    fn c14n_str(v: &Value) -> String {
        String::from_utf8(c14n_bytes(v).unwrap()).unwrap()
    }

    /// **The parallel element walk writes the array's own bytes**, commas and all, at every
    /// chunk and window boundary, through both writers: what `IoSink` streams and what
    /// `Sha256Sink` hashes are the array serialized whole, brackets aside.
    #[test]
    fn parallel_elements_write_the_serial_bytes_at_every_boundary() {
        let window = ELEMENT_CHUNK * ELEMENT_WINDOW * rayon::current_num_threads().max(1);
        for n in [
            0,
            1,
            2,
            ELEMENT_CHUNK,
            ELEMENT_CHUNK + 1,
            window,
            window + 1,
            2 * window + 3,
        ] {
            let items: Vec<Value> = (0..n)
                .map(|i| json!({"b": i, "a": format!("x{i}")}))
                .collect();
            let whole = canonical_bytes_of(&items).unwrap();
            let mut streamed = b"[".to_vec();
            let mut sink = IoSink::new(&mut streamed);
            sink.elements(&items).unwrap();
            sink.push(b"]");
            sink.finish().unwrap();
            assert_eq!(streamed, whole, "{n} elements");
            for mut hashed in [Sha256Sink::new(), Sha256Sink::parallel()] {
                hashed.push(b"[");
                hashed.elements(&items).unwrap();
                hashed.push(b"]");
                assert_eq!(hashed.finish(), sha256_hex_bytes(&whole), "{n} elements");
            }
        }
    }

    /// **The walk holds four chunk buffers per thread at most**, both windows together: one more
    /// set held while the next window fills was ~20 MiB of peak memory on a 120k-node record.
    /// Equal chunks never outgrow a buffer once filled, so each buffer keeps one address.
    #[test]
    fn parallel_elements_hold_four_chunks_per_thread() {
        let threads = rayon::current_num_threads().max(1);
        let items = vec![0u8; 8 * ELEMENT_CHUNK * threads];
        let mut buffers = std::collections::BTreeSet::new();
        par_elements(&items, |out| {
            buffers.insert(out.as_ptr());
            true
        })
        .unwrap();
        assert!(buffers.len() <= 4 * threads, "{} buffers", buffers.len());
    }

    /// **The first error in element order is the one returned**, whichever chunk fails first.
    #[test]
    fn parallel_elements_report_the_first_failure_in_order() {
        let window = ELEMENT_CHUNK * ELEMENT_WINDOW * rayon::current_num_threads().max(1);
        // Two refusals that read differently, either one first, in different chunks and windows.
        for (float, too_big) in [(5, window + 3), (ELEMENT_CHUNK + 1, 2)] {
            let mut items: Vec<Value> = (0..window + 10).map(|i| json!(i)).collect();
            items[float] = json!(0.5);
            items[too_big] = json!(u64::MAX);
            let first = canonical_bytes_of(&items).unwrap_err().to_string();
            let mut out = Vec::new();
            let mut sink = IoSink::new(&mut out);
            assert_eq!(sink.elements(&items).unwrap_err().to_string(), first);
        }
    }

    // --- parity vectors -------------------------------------------------------------------
    //
    // Lifted from Ethos's committed c14n tests (`ethos-core/src/c14n.rs`), which are themselves
    // cross-checked against a Python reference. Matching these hashes is the practical proof
    // that this clean-room implementation is byte-compatible with Ethos c14n v1 — without
    // taking a Cargo dependency on Ethos.

    #[test]
    fn parity_empty_object() {
        let v = json!({});
        assert_eq!(c14n_str(&v), "{}");
        assert_eq!(
            sha256_hex(&v).unwrap(),
            "44136fa355b3678a1146ad16f7e8649e94fb4fc21fe77e8310c060f61caaff8a"
        );
    }

    #[test]
    fn parity_key_order() {
        let v = json!({"b": 2, "a": 1, "_": 0, "Z": -3});
        assert_eq!(c14n_str(&v), r#"{"Z":-3,"_":0,"a":1,"b":2}"#);
        assert_eq!(
            sha256_hex(&v).unwrap(),
            "9e8c5fa78b63297991b5b7b45bd334ccc61bd1058c5cd8ca6ee0451f78cd6cc1"
        );
    }

    #[test]
    fn parity_strings_and_ints() {
        let v = json!({
            "text": "líne1\nl\"ine2\tend — \u{1F4A1}",
            "n_zero": 0, "n_neg": -42, "arr": [3, 1, 2], "flag": true, "nothing": null
        });
        assert_eq!(
            c14n_str(&v),
            "{\"arr\":[3,1,2],\"flag\":true,\"n_neg\":-42,\"n_zero\":0,\"nothing\":null,\"text\":\"líne1\\nl\\\"ine2\\tend — \u{1F4A1}\"}"
        );
        assert_eq!(
            sha256_hex(&v).unwrap(),
            "86b355efaa571cac1ddb71d422a9971e6042c55ec5369305cce095f2c181426e"
        );
    }

    #[test]
    fn parity_controls_and_backslash() {
        let v = json!({"bel": "\u{0007}", "backslash": "a\\b"});
        assert_eq!(
            c14n_str(&v),
            "{\"backslash\":\"a\\\\b\",\"bel\":\"\\u0007\"}"
        );
        assert_eq!(
            sha256_hex(&v).unwrap(),
            "a1cc2b96cfaf4e1d27ca13e7c2e56faadf76bd027d233fce5a57124e36ea6dfd"
        );
    }

    #[test]
    fn parity_fingerprint_manifest() {
        let v = json!({
            "config_sha256": "68cc61753d299917cc7773f069c18aca31c8ac68f43736a94cb57eee05144084",
            "payload_sha256": "dad47d0ac4ab90f60691eb884c4c7e58d38ef7b87ef3df4bf602cd6087c9c757",
            "profile_id": "ethos-deterministic-v1",
            "profile_sha256": "d6145b9210845db39ad592ea549788432b52a649778c9947f5b2d91173e38070",
            "schema_version": "1.0.0",
            "source_fingerprint": "sha256:5f70bf18a086007016e948b04aed3b82103a36bea41755b6cddfaf10ace3c6ef"
        });
        assert_eq!(
            sha256_hex(&v).unwrap(),
            "b5d30710d0c25cc38d8dec924ecaf57ae4f81276dd5dc14d75cb3b5b6bde62d3"
        );
    }

    // --- float rejection ------------------------------------------------------------------

    #[test]
    fn floats_are_rejected_at_every_depth() {
        assert!(c14n_bytes(&json!(1.5)).is_err());
        assert!(c14n_bytes(&json!({"x": 1.5})).is_err());
        assert!(c14n_bytes(&json!([0.1])).is_err());
        assert!(c14n_bytes(&json!({"a": {"b": [1, 2, {"c": 0.25}]}})).is_err());
        assert!(c14n_bytes(&json!([[[[2.5]]]])).is_err());
        assert!(c14n_bytes(&json!({"ok": 1, "bad": [{"deep": -3.5}]})).is_err());
    }

    #[test]
    fn a_float_is_an_error_not_a_rounding() {
        let e = c14n_bytes(&json!({"x": 1.5})).unwrap_err();
        assert_eq!(e.message(), "non-integer number in canonical value");
        // The nearest integer must never appear in output as a silent repair.
        assert!(c14n_bytes(&json!({"x": 1.5})).is_err());
    }

    /// Float rejection must survive a change in how `serde_json` represents numbers.
    ///
    /// The rejection works because `Number::as_i64`/`as_u64` return `None` for anything stored as
    /// a float. That is an implementation detail of a dependency, so it is pinned from the
    /// *outside*: these are values whose JSON text is float-shaped even though the value is
    /// mathematically an integer. If a future `serde_json` normalised `1.0` to an integer, or
    /// `-0` to `0`, these assertions would start failing and the change would be visible instead
    /// of silently widening what counts as canonical.
    #[test]
    fn float_shaped_text_stays_rejected_regardless_of_number_representation() {
        for text in ["1.0", "-0", "-0.0", "0.0", "1e2", "1E2", "1.5e3", "2.0"] {
            let v: Value = serde_json::from_str(text)
                .unwrap_or_else(|e| panic!("{text} should parse as JSON: {e}"));
            assert!(
                c14n_bytes(&v).is_err(),
                "`{text}` parsed to {v} and was accepted by c14n; float-shaped text must be \
                 rejected however serde_json chooses to store it"
            );
        }

        // The integer spellings of the same values remain fine. `-0` is deliberately absent:
        // JSON text `-0` is float-shaped and is asserted rejected in the loop above.
        for text in ["1", "0", "2", "100", "-1", "-100"] {
            let v: Value = serde_json::from_str(text).unwrap();
            assert!(c14n_bytes(&v).is_ok(), "`{text}` must remain canonical");
        }
    }

    #[test]
    fn integers_at_the_2_53_boundary() {
        assert!(c14n_bytes(&json!(MAX_SAFE_INT)).is_ok());
        assert!(c14n_bytes(&json!(MAX_SAFE_INT + 1)).is_err());
        assert!(c14n_bytes(&json!(-MAX_SAFE_INT)).is_ok());
        assert!(c14n_bytes(&json!(-MAX_SAFE_INT - 1)).is_err());
    }

    #[test]
    fn i64_min_errors_rather_than_panicking() {
        // `i64::MIN.abs()` overflows; `unsigned_abs` must catch it cleanly.
        assert!(c14n_bytes(&json!(i64::MIN)).is_err());
        assert!(c14n_bytes(&json!({"n": i64::MIN})).is_err());
        assert!(c14n_bytes(&json!(u64::MAX)).is_err());
    }

    // --- escaping -------------------------------------------------------------------------

    #[test]
    fn control_characters_use_lowercase_four_digit_escapes() {
        assert_eq!(c14n_str(&json!("\u{0001}")), r#""\u0001""#);
        assert_eq!(c14n_str(&json!("\u{001f}")), r#""\u001f""#);
        assert_eq!(c14n_str(&json!("\u{000b}")), r#""\u000b""#);
        // The named short escapes take precedence where they exist.
        assert_eq!(c14n_str(&json!("\u{0008}")), r#""\b""#);
        assert_eq!(c14n_str(&json!("\t")), r#""\t""#);
        assert_eq!(c14n_str(&json!("\n")), r#""\n""#);
        assert_eq!(c14n_str(&json!("\u{000c}")), r#""\f""#);
        assert_eq!(c14n_str(&json!("\r")), r#""\r""#);
    }

    #[test]
    fn non_ascii_is_literal_and_never_normalized() {
        // Space (U+0020) is the first codepoint at or above the escape threshold, so it is the
        // boundary case that must come through literally.
        assert_eq!(c14n_str(&json!(" ")), r#"" ""#);
        assert_eq!(c14n_str(&json!("é")), "\"é\"");
        assert_eq!(c14n_str(&json!("日本語")), "\"日本語\"");
        assert_eq!(c14n_str(&json!("\u{1F4A1}")), "\"\u{1F4A1}\"");

        // Precomposed é (U+00E9) and decomposed e + combining acute (U+0065 U+0301) are
        // different byte sequences and must stay different. Normalizing would silently rewrite
        // evidence a citation may quote verbatim.
        let precomposed = c14n_str(&json!("\u{00E9}"));
        let decomposed = c14n_str(&json!("\u{0065}\u{0301}"));
        assert_ne!(precomposed, decomposed);
        assert_eq!(precomposed.len(), 4); // quote + 2 UTF-8 bytes + quote
        assert_eq!(decomposed.len(), 5); // quote + 1 + 2 UTF-8 bytes + quote
    }

    #[test]
    fn only_quote_and_backslash_are_escaped_above_the_control_range() {
        assert_eq!(c14n_str(&json!("\"")), r#""\"""#);
        assert_eq!(c14n_str(&json!("\\")), r#""\\""#);
        // Solidus is NOT escaped — a `\/` would be valid JSON but different bytes.
        assert_eq!(c14n_str(&json!("/")), r#""/""#);
    }

    #[test]
    fn keys_are_escaped_by_the_same_rule_as_values() {
        let v = json!({"a\nb": 1});
        assert_eq!(c14n_str(&v), "{\"a\\nb\":1}");
    }

    // --- structure ------------------------------------------------------------------------

    #[test]
    fn no_whitespace_anywhere() {
        let s = c14n_str(&json!({"a": [1, 2, {"b": "c"}], "d": null}));
        assert!(
            !s.contains(' '),
            "canonical output must not contain spaces: {s}"
        );
        assert!(!s.contains('\n'));
        assert_eq!(s, r#"{"a":[1,2,{"b":"c"}],"d":null}"#);
    }

    #[test]
    fn array_order_is_preserved_because_it_is_semantic() {
        // Element order IS reading order; sorting arrays would destroy meaning.
        assert_eq!(c14n_str(&json!([3, 1, 2])), "[3,1,2]");
    }

    #[test]
    fn key_order_is_by_code_point_not_ascii_case_or_locale() {
        // Uppercase sorts before lowercase; '_' (0x5F) sits between them.
        let v = json!({"a": 1, "A": 2, "_": 3, "b": 4, "B": 5});
        assert_eq!(c14n_str(&v), r#"{"A":2,"B":5,"_":3,"a":1,"b":4}"#);

        // Non-ASCII keys sort by code point, above all ASCII.
        let v = json!({"é": 1, "z": 2, "A": 3});
        assert_eq!(c14n_str(&v), "{\"A\":3,\"z\":2,\"é\":1}");
    }

    #[test]
    fn nested_objects_are_sorted_at_every_level() {
        let v = json!({"z": {"y": 1, "x": 2}, "a": {"c": 3, "b": 4}});
        assert_eq!(c14n_str(&v), r#"{"a":{"b":4,"c":3},"z":{"x":2,"y":1}}"#);
    }

    #[test]
    fn a_colliding_flatten_is_refused_not_collapsed() {
        // `to_value` would keep whichever field came last; the streaming route
        // refuses, because a silently dropped field is worse than a loud error.
        #[derive(serde::Serialize)]
        struct Inner {
            id: u32,
        }
        #[derive(serde::Serialize)]
        struct Colliding {
            id: u32,
            #[serde(flatten)]
            inner: Inner,
        }
        let err = canonical_bytes_of(&Colliding {
            id: 1,
            inner: Inner { id: 2 },
        })
        .unwrap_err();
        assert_eq!(err.message(), "duplicate key \"id\" in canonical value");

        // The non-colliding flatten shape both artifact writers use stays
        // byte-equal with the Value route.
        #[derive(serde::Serialize)]
        struct Fine {
            top: u32,
            #[serde(flatten)]
            inner: Inner,
        }
        let fine = Fine {
            top: 1,
            inner: Inner { id: 2 },
        };
        assert_eq!(
            canonical_bytes_of(&fine).unwrap(),
            c14n_bytes(&serde_json::to_value(&fine).unwrap()).unwrap(),
        );
    }

    /// **The largest member is byte-identical wherever it sorts** — first, middle, last, alone —
    /// plus the empty object and a nested value, each against the `Value` route. Written for the
    /// top-level adopt path `finish` once had; `Value`'s maps arrive sorted, so the in-place
    /// permutation that replaced it is exercised by the out-of-order property below.
    #[test]
    fn the_largest_member_is_byte_identical_wherever_it_sorts() {
        let big = "y".repeat(10_000);
        for v in [
            json!({ "a": big, "m": "x", "z": [1, 2] }),
            json!({ "a": "x", "m": big, "z": [1, 2] }),
            json!({ "a": "x", "m": [1, 2], "z": big }),
            json!({ "only": big }),
            json!({}),
            json!({ "a": { "nested": big, "b": 1 }, "q\"uote": "k", "\u{e9}": 2 }),
        ] {
            assert_eq!(
                canonical_bytes_of(&v).expect("streaming"),
                c14n_bytes(&v).expect("value route"),
                "{v}"
            );
        }
    }

    /// A struct variant opens its `{"Variant":` wrapper in `out` before its members, so its body
    /// does not start at 0; its members arrive out of order and are permuted behind the wrapper,
    /// which still has to close.
    #[test]
    fn a_top_level_struct_variant_still_closes_its_wrapper() {
        #[derive(serde::Serialize)]
        enum E {
            Variant { small: u8, large: String },
        }
        let v = E::Variant {
            small: 1,
            large: "z".repeat(10_000),
        };
        assert_eq!(
            canonical_bytes_of(&v).expect("streaming"),
            c14n_bytes(&serde_json::to_value(&v).expect("value")).expect("value route"),
        );
    }

    #[test]
    fn streaming_refusals_carry_the_value_route_messages_byte_for_byte() {
        // The refusal text is part of the contract's determinism: a consumer
        // diagnosing a failure must see one message whichever route produced it.
        let float = serde_json::json!({"x": 1.5});
        assert_eq!(
            canonical_bytes_of(&float).unwrap_err().message(),
            c14n_bytes(&float).unwrap_err().message(),
        );
        let too_big = serde_json::json!({"x": MAX_SAFE_INT + 1});
        assert_eq!(
            canonical_bytes_of(&too_big).unwrap_err().message(),
            c14n_bytes(&too_big).unwrap_err().message(),
        );
    }

    #[test]
    fn streaming_serializes_rust_shapes_the_value_route_agrees_on() {
        // Shapes that reach the serializer as Rust types rather than Values:
        // structs, options, enums in every variant form, nested maps.
        #[derive(serde::Serialize)]
        struct Probe {
            b: Option<u32>,
            a: Vec<&'static str>,
            #[serde(skip_serializing_if = "Option::is_none")]
            skipped: Option<bool>,
            map: std::collections::BTreeMap<String, i64>,
        }
        let probe = Probe {
            b: None,
            a: vec!["z", "a"],
            skipped: None,
            map: [("k2".to_string(), 2), ("k1".to_string(), 1)].into(),
        };
        assert_eq!(
            canonical_bytes_of(&probe).unwrap(),
            c14n_bytes(&serde_json::to_value(&probe).unwrap()).unwrap(),
        );

        #[derive(serde::Serialize)]
        #[serde(rename_all = "snake_case")]
        enum Variants {
            Unit,
            Newtype(u8),
            Tuple(u8, u8),
            Struct { z: u8, a: u8 },
        }
        for variant in [
            Variants::Unit,
            Variants::Newtype(1),
            Variants::Tuple(1, 2),
            Variants::Struct { z: 1, a: 2 },
        ] {
            assert_eq!(
                canonical_bytes_of(&variant).unwrap(),
                c14n_bytes(&serde_json::to_value(&variant).unwrap()).unwrap(),
            );
        }
    }

    // --- property tests -------------------------------------------------------------------

    fn arb_canonical_value() -> impl Strategy<Value = Value> {
        let leaf = prop_oneof![
            Just(Value::Null),
            any::<bool>().prop_map(Value::from),
            (-MAX_SAFE_INT..=MAX_SAFE_INT).prop_map(Value::from),
            "\\PC*".prop_map(Value::from),
        ];
        leaf.prop_recursive(4, 32, 8, |inner| {
            prop_oneof![
                proptest::collection::vec(inner.clone(), 0..6).prop_map(Value::Array),
                proptest::collection::btree_map("\\PC*", inner, 0..6)
                    .prop_map(|m| Value::Object(m.into_iter().collect())),
            ]
        })
    }

    /// A value whose object members reach the serializer in the order they are listed.
    ///
    /// `Value`'s maps always arrive sorted — a `BTreeMap`, or under `preserve_order` an insertion
    /// order `arb_canonical_value` takes from one — so no property above ever makes `finish`
    /// permute. A struct's field declarations do, on every node of every representation.
    #[derive(Clone, Debug)]
    enum Arriving {
        Leaf(Value),
        Array(Vec<Arriving>),
        Object(Vec<(String, Arriving)>),
    }

    impl Arriving {
        fn to_value(&self) -> Value {
            match self {
                Self::Leaf(v) => v.clone(),
                Self::Array(items) => Value::Array(items.iter().map(Self::to_value).collect()),
                Self::Object(members) => Value::Object(
                    members
                        .iter()
                        .map(|(k, v)| (k.clone(), v.to_value()))
                        .collect(),
                ),
            }
        }
    }

    impl serde::Serialize for Arriving {
        fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
            match self {
                Self::Leaf(v) => serde::Serialize::serialize(v, s),
                Self::Array(items) => s.collect_seq(items),
                Self::Object(members) => s.collect_map(members.iter().map(|(k, v)| (k, v))),
            }
        }
    }

    fn arb_arriving() -> impl Strategy<Value = Arriving> {
        arb_canonical_value()
            .prop_map(Arriving::Leaf)
            .prop_recursive(4, 32, 8, |inner| {
                prop_oneof![
                    proptest::collection::vec(inner.clone(), 0..6).prop_map(Arriving::Array),
                    proptest::collection::btree_map("\\PC*", inner, 0..6)
                        .prop_map(|m| m.into_iter().collect::<Vec<_>>())
                        .prop_shuffle()
                        .prop_map(Arriving::Object),
                ]
            })
    }

    /// Every ASCII byte at every place in strings up to 70 long: an escape is seen wherever it
    /// stands, and no other byte is taken for one.
    #[test]
    fn write_string_sees_an_escape_at_every_place() {
        for len in 1..=70 {
            for at in 0..len {
                for b in 0..0x80u8 {
                    let mut bytes = vec![b'x'; len];
                    bytes[at] = b;
                    let s = String::from_utf8(bytes).unwrap();
                    let mut out = Vec::new();
                    write_string(&s, &mut out);
                    assert_eq!(out, serde_json::to_string(&s).unwrap().into_bytes());
                }
            }
        }
    }

    /// Strings dense in what `write_string` escapes — every C0 control, the quote, the
    /// backslash — between arbitrary chars, so multi-byte runs sit on both sides of an escape.
    /// `"\\PC*"`, which every property above draws from, generates no control character at all.
    fn arb_escapable_string() -> impl Strategy<Value = String> {
        let c = prop_oneof![
            (0u8..0x20).prop_map(char::from),
            Just('"'),
            Just('\\'),
            any::<char>(),
        ];
        proptest::collection::vec(c, 0..32).prop_map(String::from_iter)
    }

    proptest! {
        /// The idempotence gate: `c14n(parse(c14n(v))) == c14n(v)`.
        #[test]
        fn c14n_is_idempotent(v in arb_canonical_value()) {
            let once = c14n_bytes(&v).unwrap();
            let reparsed: Value = serde_json::from_slice(&once).unwrap();
            let twice = c14n_bytes(&reparsed).unwrap();
            prop_assert_eq!(once, twice);
        }

        /// Canonical output is always valid JSON that parses back to an equal value.
        #[test]
        fn c14n_output_reparses_equal(v in arb_canonical_value()) {
            let bytes = c14n_bytes(&v).unwrap();
            let reparsed: Value = serde_json::from_slice(&bytes).unwrap();
            prop_assert_eq!(&reparsed, &v);
        }

        /// Canonical output is always valid UTF-8.
        #[test]
        fn c14n_output_is_utf8(v in arb_canonical_value()) {
            prop_assert!(String::from_utf8(c14n_bytes(&v).unwrap()).is_ok());
        }

        /// The streaming serializer is the same contract by a cheaper route: for any
        /// canonicalizable value, both paths produce identical bytes.
        #[test]
        fn canonical_bytes_of_matches_the_value_route(v in arb_canonical_value()) {
            prop_assert_eq!(canonical_bytes_of(&v).unwrap(), c14n_bytes(&v).unwrap());
        }

        /// Members that arrive in any order are permuted into the `Value` route's bytes, at every
        /// depth and wherever the largest member sorts.
        #[test]
        fn members_arriving_out_of_order_are_permuted_into_the_value_routes_bytes(
            a in arb_arriving()
        ) {
            prop_assert_eq!(canonical_bytes_of(&a).unwrap(), c14n_bytes(&a.to_value()).unwrap());
        }

        /// **`write_string` against an implementation it shares no code with.** Both routes above
        /// call it, so their equivalence cannot see a fault in it. `serde_json` escapes exactly
        /// the c14n v1 set — `"`, `\`, the five short control escapes, every other C0 control as
        /// lowercase `\u00xx`, nothing else — so its bytes are the reference.
        #[test]
        fn write_string_escapes_exactly_as_serde_json_does(s in arb_escapable_string()) {
            let mut out = Vec::new();
            write_string(&s, &mut out);
            prop_assert_eq!(out, serde_json::to_string(&s).unwrap().into_bytes());
        }

        /// Key insertion order never reaches the output.
        #[test]
        fn key_insertion_order_is_irrelevant(mut keys in proptest::collection::vec("[a-z]{1,4}", 1..8)) {
            keys.sort();
            keys.dedup();
            let forward: serde_json::Map<String, Value> =
                keys.iter().map(|k| (k.clone(), Value::from(1))).collect();
            let backward: serde_json::Map<String, Value> =
                keys.iter().rev().map(|k| (k.clone(), Value::from(1))).collect();
            prop_assert_eq!(
                c14n_bytes(&Value::Object(forward)).unwrap(),
                c14n_bytes(&Value::Object(backward)).unwrap()
            );
        }
    }
}
