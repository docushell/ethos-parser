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

//! What `lopdf` reads to open a file, held to 1 MiB and [`MAX_OPEN_READS`] times the file's own
//! bytes (decision #209).
//!
//! `lopdf` 0.44 reads what each cross-reference row places again, whatever another row read there,
//! and what each entry of an object stream's index places, and keeps every copy. One array of 10 KB
//! under 2,000 rows took 1.3 GB, and under 2,000 entries of one object stream as much, in a file of
//! 4 KB. It unpacks every object stream, and one of 64 KB took 5 GB. No ceiling on one object or
//! one stream bounds how often either is read, so what they come to is counted before it is read.
//!
//! What the rows place is counted before `lopdf` loads the file ([`Reads::place`]), and each
//! cross-reference stream as it is read. Two things `lopdf` does uncounted it is kept from
//! ([`defer`]), and they are done here ([`Reads::finish`]): unpacking object streams, and finding
//! the data of a stream whose `/Length` did not resolve while it was parsed. An encrypted file,
//! which no filter reaches, is loaded without the rows of objects in object streams.

use std::collections::{BTreeMap, HashMap};

use ethos_parser_core::EngineError;
use lopdf::xref::XrefEntry;
use lopdf::{Document, Object, ObjectId, ObjectStream, Stream};

use crate::budget::{predictor_row, wide_row, FREE_OPEN_READS, MAX_DECODED_BYTES, MAX_OPEN_READS};
use crate::document::{dictionary_end, literal_string_end};
use crate::freed::{after, eol, header, space, uint, Mentions, MAX_LENGTH_READS};

/// What a `/Length` says: how many bytes, or the number of the object that does.
#[derive(Clone, Copy)]
pub(crate) enum Length {
    Bytes(usize),
    In(u32),
}

/// Every `/Length` of a file, by where its `/` is.
pub(crate) type Lengths = BTreeMap<usize, Length>;

/// What the integer or reference at `i` states as a `/Length`. `skip` gives where the white space
/// and comments from an index end.
pub(crate) fn length_at(
    bytes: &[u8],
    i: usize,
    skip: &mut impl FnMut(usize) -> usize,
) -> Option<Length> {
    // `lopdf` reads a `+`, and no reference behind it; one is read here all the same, which counts
    // no less.
    let (value, i) = uint(bytes, i + usize::from(bytes.get(i) == Some(&b'+')))?;
    let mut reference = || {
        let (_, i) = uint(bytes, skip(i))?;
        after(bytes, skip(i), b"R")
    };
    match reference() {
        Some(_) => u32::try_from(value).ok().map(Length::In),
        None => usize::try_from(value).ok().map(Length::Bytes),
    }
}

/// Where a stream's data is, or the bare dictionary `lopdf` reads where it is not.
enum Data {
    At(std::ops::Range<usize>),
    Bare(lopdf::Dictionary),
}

/// What `lopdf` finds at the object a `/Length` names.
#[derive(Default)]
pub(crate) struct Target {
    /// What reading it costs, with the objects it is read through.
    pub(crate) reads: usize,
    /// The integer it is.
    pub(crate) length: Option<usize>,
}

/// `lopdf`'s load filter that leaves to [`Reads::finish`] what `lopdf` does without counting it:
/// each object stream stays packed, and each stream whose data `lopdf` did not find, without it.
///
/// `lopdf` keeps each of the file's own objects as this leaves it, and ignores what it returns but
/// `None`, which would drop the object.
pub(crate) fn defer(id: ObjectId, object: &mut Object) -> Option<(ObjectId, Object)> {
    if let Object::Stream(stream) = object {
        if stream.dict.has_type(b"ObjStm") {
            stream.dict.set("Type", Object::Null);
            // The mark of one to unpack, which no file can state.
            stream.allows_compression = false;
        }
        if stream.start_position.is_some() {
            // One byte, so that `lopdf` does not read the data of a stream that has none
            // (`read_stream_content`), uncounted.
            stream.content = vec![0];
        }
    }
    Some((id, Object::Null))
}

/// What opening a file still may read.
#[derive(Clone, Copy)]
pub(crate) struct Reads {
    left: usize,
    ceiling: usize,
}

impl Reads {
    pub(crate) fn of(bytes: &[u8]) -> Self {
        let own = bytes.len().saturating_mul(MAX_OPEN_READS);
        let ceiling = own.saturating_add(FREE_OPEN_READS);
        let left = ceiling;
        Self { left, ceiling }
    }

    /// # Errors
    ///
    /// [`EngineError::ResourceLimit`] once less than `reads` is left.
    pub(crate) fn take(&mut self, reads: usize) -> Result<(), EngineError> {
        self.left = self
            .left
            .checked_sub(reads)
            .ok_or_else(|| EngineError::ResourceLimit {
                limit: format!(
                    "bytes read to open the file, 1 MiB and {MAX_OPEN_READS} times its own"
                ),
                configured: self.ceiling.to_string(),
            })?;
        Ok(())
    }

    /// Take what `lopdf` reads of `bytes` for the objects `table` places at an offset. `bytes` may
    /// be a copy of the file that ends in a section of its own: a row at `end`, where the file
    /// ends, or past it, leads nowhere in it, and reads nothing.
    ///
    /// Returns whether what the rows at byte 0 read, the file's first object for each, fits in what
    /// is left; where it does, it is taken. They are the only rows that place nothing, so the file
    /// can be loaded without them ([`crate::freed::Sections::reload`]).
    pub(crate) fn place(
        &mut self,
        bytes: &[u8],
        end: usize,
        lengths: &Lengths,
        table: &Mentions,
        encrypted: bool,
    ) -> Result<bool, EngineError> {
        let targets = crate::freed::lengths_end(bytes, end, lengths, table, self)?;
        let mut at_zero = 0usize;
        for entry in table.values().flatten() {
            match *entry {
                XrefEntry::Normal { offset: 0, .. } => at_zero += 1,
                XrefEntry::Normal { offset, .. } if offset as usize >= end => {}
                XrefEntry::Normal { offset, .. } => {
                    let at = offset as usize;
                    self.take(read_at(bytes, at, lengths, &targets))?;
                    if encrypted {
                        // `lopdf` copies an encrypted file's object first, to the next `endobj`
                        // (`reader.rs`, `extract_raw_object`).
                        let rest = bytes.get(at..).unwrap_or_default();
                        let end = rest.windows(6).position(|w| w == b"endobj");
                        self.take(end.unwrap_or(rest.len()))?;
                    }
                }
                _ => {}
            }
        }
        // Taken where they fit: past that the file is loaded without them.
        let at_zero = at_zero.saturating_mul(read_at(bytes, 0, lengths, &targets));
        Ok(self.take(at_zero).is_ok())
    }

    /// Do for `doc`, whose own objects `lopdf` loaded from `bytes` by `table`, what is left of its
    /// load (`reader.rs`, `load_objects_raw` and `load_encrypted_document`).
    pub(crate) fn finish(
        &mut self,
        doc: &mut Document,
        bytes: &[u8],
        table: &Mentions,
    ) -> Result<(), EngineError> {
        if doc.encryption_state.is_some() {
            // No filter reaches an encrypted file, so the object streams `table` stores objects in
            // are marked here: `lopdf` unpacks no other (`load_encrypted_document`).
            for number in table.values().filter_map(container) {
                if let Some(Object::Stream(stream)) = doc.objects.get_mut(&(number, 0)) {
                    stream.allows_compression = false;
                }
            }
            // It sets `/Length` to what it deciphered, 0 for a stream without data: the one read is
            // the one the file writes.
            for (&id, object) in &mut doc.objects {
                let Object::Stream(stream) = object else {
                    continue;
                };
                let Some(Some(XrefEntry::Normal { offset, .. })) = table.get(&id.0) else {
                    continue;
                };
                let written = bytes.get(*offset as usize..).and_then(crate::freed::object);
                let written = written.filter(|_| stream.start_position.is_some());
                if let Some(Object::Stream(written)) = written {
                    stream.dict = written.dict;
                }
            }
        }
        // Until nothing changes: an object stream may hold the `/Length` of a stream, and of
        // another object stream, though PDF 32000-1 §7.5.7 forbids that one. A file needs three
        // rounds; each walks every object, so a chain whose rows lead to the next link's bytes,
        // which no length check follows, took one for each link: 178 KB took 17 s.
        let mut rounds = 0;
        while self.find_data(doc, bytes, table)? | self.unpack(doc, table)? {
            rounds += 1;
            if rounds > MAX_LENGTH_READS {
                return Err(EngineError::Malformed {
                    what: "pdf object".into(),
                    detail: format!(
                        "streams whose /Length an object stream holds are nested more than \
                         {MAX_LENGTH_READS} deep"
                    ),
                });
            }
        }
        // One that never had its data is left as `lopdf` leaves it.
        for object in doc.objects.values_mut() {
            if let Object::Stream(stream) = object {
                unmark(stream);
            }
        }
        Ok(())
    }

    /// Give each stream of `doc` still without its data what its `/Length` now resolves to, and
    /// say whether any changed. `lopdf` takes that whatever stands behind it. Here `endstream` has
    /// to follow it, or the stream is left empty, which the file is refused for unless `endstream`
    /// follows at once, where it has no data; or, where an object stream holds the length, made
    /// its bare dictionary, as `lopdf` makes it.
    fn find_data(
        &mut self,
        doc: &mut Document,
        bytes: &[u8],
        table: &Mentions,
    ) -> Result<bool, EngineError> {
        let state = doc.encryption_state.clone();
        let found = doc.objects.iter().filter_map(|(&id, object)| {
            let stream = object.as_stream().ok()?;
            let start = stream.start_position?;
            // `lopdf` parses an encrypted file's object from a copy that starts at its offset, so
            // `start` counts from there.
            let copied = match table.get(&id.0) {
                Some(Some(XrefEntry::Normal { offset, .. })) if state.is_some() => *offset as usize,
                _ => 0,
            };
            let dict = &stream.dict;
            let data = || {
                let named = dict.get(b"Length").ok()?;
                // It unpacks an object stream only where its length resolves at once: to an
                // integer, or to an object that is one.
                let length = match stream.allows_compression {
                    true => doc.dereference(named).ok()?.1,
                    false => doc.objects.get(&named.as_reference().ok()?)?,
                };
                let length = usize::try_from(length.as_i64().ok()?).ok()?;
                let start = start.checked_add(copied)?;
                if data_end(bytes, start, length).is_some() {
                    return Some(Data::At(start..start + length));
                }
                // Where an object stream holds the length, `lopdf` resolves it while it parses the
                // stream, and reads one whose data does not end at `endstream` as its dictionary.
                let held = named.as_reference().ok().and_then(|id| table.get(&id.0));
                held.and_then(container).map(|_| Data::Bare(dict.clone()))
            };
            Some((id, data()))
        });
        let mut changed = false;
        for (id, data) in found.collect::<Vec<_>>() {
            let Some(object) = doc.objects.get_mut(&id) else {
                continue;
            };
            match (data, &mut *object) {
                (Some(Data::At(data)), Object::Stream(stream)) => {
                    self.take(data.len())?;
                    stream.set_content(bytes[data].to_vec());
                    stream.start_position = None;
                }
                (Some(Data::Bare(dict)), _) => *object = Object::Dictionary(dict),
                (_, Object::Stream(stream)) => {
                    stream.content.clear();
                    continue;
                }
                _ => continue,
            }
            changed = true;
            if let Some(state) = &state {
                // As [`crate::document`] decrypts what `lopdf` did not: one that does not decrypt
                // would keep its ciphertext, read as what it says.
                crate::document::decrypt(state, id, object).map_err(|e| {
                    EngineError::Malformed {
                        what: "pdf object".into(),
                        detail: format!("object {} {} R did not decrypt: {e}", id.0, id.1),
                    }
                })?;
            }
        }
        Ok(changed)
    }

    /// Unpack the object streams of `doc` that are marked and have their data, and say whether
    /// any were. Only what `table` lists in that stream is taken from it, where `lopdf` also takes
    /// what no section lists: a copy it holds never stands for an object listed elsewhere.
    fn unpack(&mut self, doc: &mut Document, table: &Mentions) -> Result<bool, EngineError> {
        let (mut held, mut unread, mut any) = (Vec::new(), Vec::new(), false);
        for (&id, object) in &mut doc.objects {
            let Object::Stream(stream) = object else {
                continue;
            };
            if stream.allows_compression || stream.start_position.is_some() {
                continue;
            }
            unmark(stream);
            any = true;
            match self.objects(stream)? {
                Some(objects) => held.extend(objects.into_iter().filter(|((number, _), _)| {
                    table.get(number).and_then(container) == Some(id.0)
                })),
                None => unread.push(id),
            }
        }
        // `lopdf` drops one it cannot read, but not of an encrypted file.
        unread.retain(|_| doc.encryption_state.is_none());
        for id in unread {
            doc.objects.remove(&id);
        }
        doc.objects.extend(held);
        Ok(any)
    }

    /// The objects the object stream `stream` holds, or `None` where `lopdf` cannot read it.
    fn objects(
        &mut self,
        stream: &mut Stream,
    ) -> Result<Option<BTreeMap<ObjectId, Object>>, EngineError> {
        let left = self.left;
        if self.decode(stream)?.is_err() {
            return Ok(None);
        }
        // Counted once: what its filters give, or what its index's entries read of it where that
        // is more.
        let decoded = left - self.left;
        self.take(held(stream, left).saturating_sub(decoded))?;
        let held = ObjectStream::new_with_limit(stream, Some(MAX_DECODED_BYTES));
        Ok(held.ok().map(|held| held.objects))
    }

    /// Decode `stream` in place, as `lopdf` does, taking what each of its filters gives.
    ///
    /// # Errors
    ///
    /// As [`Reads::take`], and within it `lopdf`'s error where it does not decode.
    pub(crate) fn decode(
        &mut self,
        stream: &mut Stream,
    ) -> Result<Result<(), lopdf::Error>, EngineError> {
        use lopdf::{DecompressError::MemoryLimitExceeded, Error::Decompress};
        if wide_row(stream) {
            return Ok(Err(lopdf::Error::InvalidStream("predictor row".into())));
        }
        // `lopdf` reads a stream of no `/Filter` as it is written, and one of an empty list of
        // them as nothing.
        let filters = stream.filters().map(|filters| {
            let filters = filters.into_iter();
            filters.map(<[u8]>::to_vec).collect::<Vec<_>>()
        });
        if filters.as_ref().is_ok_and(Vec::is_empty) {
            stream.content.clear();
        }
        for filter in filters.unwrap_or_default() {
            stream.dict.set("Filter", Object::Name(filter));
            // A predictor fills two rows before it reads any data.
            self.take(predictor_row(stream).saturating_mul(2))?;
            let limit = MAX_DECODED_BYTES.min(self.left);
            match stream.decompressed_content_with_limit(limit) {
                Ok(content) => {
                    self.take(content.len())?;
                    stream.content = content;
                }
                Err(e) => {
                    if matches!(e, Decompress(MemoryLimitExceeded { .. })) {
                        // `lopdf` stops once it holds `limit + 1` bytes.
                        self.take(limit + 1)?;
                    }
                    return Ok(Err(e));
                }
            }
        }
        let content = std::mem::take(&mut stream.content);
        stream.set_plain_content(content);
        Ok(Ok(()))
    }
}

/// `stream` as the file writes it, where [`defer`] or [`Reads::finish`] marked it to unpack.
fn unmark(stream: &mut Stream) {
    if !stream.allows_compression {
        stream.allows_compression = true;
        if stream.dict.get(b"Type").is_ok_and(Object::is_null) {
            stream.dict.set("Type", Object::Name(b"ObjStm".to_vec()));
        }
    }
}

/// The number of the object stream `entry` says an object is in.
fn container(entry: &Option<XrefEntry>) -> Option<u32> {
    match entry {
        Some(XrefEntry::Compressed { container, .. }) => Some(*container),
        _ => None,
    }
}

/// What `lopdf` reads of the decoded object stream `stream` at the offsets its index states
/// (`object_stream.rs`, `new_with_limit`), counted no further than past `left`.
fn held(stream: &Stream, left: usize) -> usize {
    let content = &stream.content;
    let index = || {
        let first = stream.dict.get(b"First").ok()?.as_i64().ok()?;
        let first = usize::try_from(first).ok()?;
        Some((first, std::str::from_utf8(content.get(..first)?).ok()?))
    };
    let Some((first, index)) = index() else {
        return 0;
    };
    let offsets = index.split_whitespace().skip(1).step_by(2);
    let offsets = offsets.filter_map(|at| first.checked_add(at.parse::<u32>().ok()? as usize));
    let mut offsets = offsets.filter(|&at| at < content.len()).peekable();
    // What values that end before the next one starts hold beside their bytes counts once.
    let (mut read, mut reached) = (cost(content) - content.len(), 0);
    while let Some(at) = offsets.next().filter(|_| read <= left) {
        let next = offsets.peek().copied().unwrap_or(content.len());
        // Only ahead of every value before it: what is read again costs all of it again.
        let ahead = at >= reached && next > at;
        reached = reached.max(next).max(at);
        read = read.saturating_add(if ahead && closed(&content[at..next]) {
            next - at
        } else {
            let blank = content[at..].iter().take_while(|c| c.is_ascii_whitespace());
            cost(&content[at..value_end(content, at + blank.count())])
        });
    }
    read
}

/// Whether a value `lopdf` reads from where `bytes` start ends in them: every bracket closes, none
/// is in a string or a comment, and no token runs past the last byte.
fn closed(bytes: &[u8]) -> bool {
    let (mut open, mut hidden) = (0i32, false);
    for c in bytes {
        open += i32::from(matches!(c, b'[' | b'<')) - i32::from(matches!(c, b']' | b'>'));
        hidden |= matches!(c, b'(' | b'%');
    }
    let last = bytes.last().is_some_and(|c| b" \t\n\r\0\x0c]>".contains(c));
    open == 0 && !hidden && last
}

/// What `lopdf` reads of `bytes` for the object at `at`, with the data of a stream and the object
/// its `/Length` names, one of `targets`.
pub(crate) fn read_at(
    bytes: &[u8],
    at: usize,
    lengths: &Lengths,
    targets: &HashMap<u32, Target>,
) -> usize {
    let Some((_, start)) = header(bytes, at) else {
        return integers_end(bytes, at) - at;
    };
    let start = blank(bytes, start);
    let value_end = value_end(bytes, start);
    let mut reads = cost(&bytes[at..value_end]);
    let data = || {
        let i = after(bytes, value_end, b"stream")?;
        let blank = |c: &&u8| b" \t".contains(c);
        eol(bytes, i + bytes[i..].iter().take_while(blank).count())
    };
    let mut end = value_end;
    if let Some(data) = data() {
        // The longest that ends at `endstream`, where the dictionary, or one inside it, states more
        // than one: `lopdf` takes its own, which is never longer.
        for (_, length) in lengths.range(start..value_end) {
            let length = match length {
                Length::Bytes(length) => Some(*length),
                Length::In(number) => targets.get(number).and_then(|target| {
                    reads = reads.saturating_add(target.reads);
                    target.length
                }),
            };
            let data_end = length.and_then(|length| data_end(bytes, data, length));
            end = end.max(data_end.unwrap_or(0));
        }
    }
    let end = after(bytes, blank(bytes, end), b"endobj").unwrap_or(end);
    reads.saturating_add(blank(bytes, end) - value_end)
}

/// Where `endstream` ends behind `length` bytes of data from `start`, if it is there.
fn data_end(bytes: &[u8], start: usize, length: usize) -> Option<usize> {
    let end = start.checked_add(length)?;
    after(bytes, eol(bytes, end).unwrap_or(end), b"endstream")
}

/// What reading `value` costs: a byte each, 8 more for each `[`, where `lopdf` makes room for four
/// objects, or 3 for each `/` where that is more, for names with no letter.
fn cost(value: &[u8]) -> usize {
    // In chunks of 255, the most a `u8` counts, so that the compiler compares 16 bytes at a time.
    let count = |byte: u8| -> usize {
        let one = |some: &[u8]| some.iter().map(|&c| u8::from(c == byte)).sum::<u8>();
        value.chunks(255).map(|some| usize::from(one(some))).sum()
    };
    (value.len() + 8 * count(b'[')).max(3 * count(b'/'))
}

/// Where `lopdf` stops reading the value at `start`: behind the white space and comments that
/// follow it, or where `bytes` end if it does not.
fn value_end(bytes: &[u8], start: usize) -> usize {
    let up_to = |ends: &[u8]| {
        let rest = bytes.get(start + 1..)?;
        Some(start + 1 + rest.iter().position(|c| ends.contains(c))?)
    };
    let end = match bytes.get(start..) {
        Some([b'<', b'<', ..] | [b'[', ..]) => dictionary_end(bytes, start),
        Some([b'(', ..]) => literal_string_end(bytes, start),
        Some([b'<', ..]) => up_to(b">").map(|i| i + 1),
        _ => up_to(b" \t\n\r\0\x0c()<>[]{}/%"),
    };
    // An integer is read on for the rest of a reference.
    blank(bytes, end.unwrap_or(bytes.len())).max(integers_end(bytes, start))
}

/// Where the white space, digits, white space, digits and white space from `at` on end, which is
/// as far as `lopdf` reads to find no header or reference there.
fn integers_end(bytes: &[u8], at: usize) -> usize {
    let digits = |i: usize| {
        let rest = bytes.get(i..).unwrap_or_default();
        i + rest.iter().take_while(|c| c.is_ascii_digit()).count()
    };
    let i = digits(blank(bytes, at));
    blank(bytes, digits(blank(bytes, i)))
}

/// How far [`space`] reads: to the end of `bytes` for a comment no line end closes.
fn blank(bytes: &[u8], i: usize) -> usize {
    let end = space(bytes, i);
    match bytes.get(end) {
        Some(b'%') => bytes.len(),
        _ => end,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **A value costs its bytes, 8 more for each `[`, or 3 for each `/` where that is more**
    /// (decision #209), counted 255 bytes at a time.
    #[test]
    fn what_a_value_costs() {
        assert_eq!(cost(b"1 0 R"), 5);
        assert_eq!(cost(b"[[]]"), 4 + 2 * 8);
        assert_eq!(cost(b"///"), 3 * 3);
        assert_eq!(cost(b"[/]"), 3 + 8);
        assert_eq!(cost(&[b'['; 600]), 600 * 9);
    }

    /// **What `lopdf` reads at an offset** (decision #209): a value to the first delimiter behind
    /// it, an array with what it holds, a comment no line end closes to the end of the file, and a
    /// stream's data as far as the longest `/Length` of its own dictionary that ends at
    /// `endstream`.
    #[test]
    fn what_lopdf_reads_at_an_offset() {
        let none = (Lengths::new(), HashMap::new());
        let at = |bytes: &[u8]| read_at(bytes, 0, &none.0, &none.1);
        assert_eq!(at(b"1 0 obj /a(xyz) endobj"), 10);
        assert_eq!(at(b"1 0 obj [[]]"), 12 + 2 * 8);
        assert_eq!(at(b"  12 34 %x"), 10);
        let object = b"1 0 obj << /A << /Length 3 >> /Length 17 >> stream\nabc\nendstream xyz\n\
                       endstream\nendobj\n";
        let other = b"2 0 obj << /Length 2 >> stream\nzz\nendstream\nendobj\n";
        let bytes = [object.as_slice(), other].concat();
        let keys = bytes
            .windows(7)
            .enumerate()
            .filter(|(_, w)| w == b"/Length");
        let mut lengths: Lengths = keys
            .map(|(at, _)| at)
            .zip([3, 17, 2])
            .map(|(at, n)| (at, Length::Bytes(n)))
            .collect();
        // A length outside the dictionary that would reach the last `endstream` decides nothing.
        let data = object
            .windows(7)
            .position(|w| w == b"stream\n")
            .expect("data")
            + 7;
        let far = bytes.len() - b"\nendstream\nendobj\n".len() - data;
        lengths.insert(object.len(), Length::Bytes(far));
        assert_eq!(read_at(&bytes, 0, &lengths, &HashMap::new()), object.len());
    }

    /// **A file may read as much as its ceiling, and no more** (decision #209).
    #[test]
    fn a_file_may_read_exactly_its_ceiling() {
        let mut reads = Reads::of(b"ab");
        reads
            .take((1 << 20) + 2 * MAX_OPEN_READS)
            .expect("the ceiling");
        reads.take(1).expect_err("past it");
    }
}
