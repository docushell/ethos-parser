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

//! What a file's cross-reference sections say, where `lopdf` reads them otherwise (review
//! 2026-09-26, decision #207).
//!
//! **An object a later revision deleted.** An update deletes an object by writing a free entry for
//! its number in the newer section. `lopdf` 0.44 records no free entry — its table parser skips `f`
//! rows and its stream decoder skips type 0 — and merges sections newest first with `or_insert`, so
//! an older section's in-use entry fills the gap and the deleted object loads as live: a comment
//! removed before sharing, a superseded content stream, text a redaction by incremental update
//! replaced.
//!
//! **An object an earlier hybrid revision stored.** A hybrid-reference file's trailer names, in
//! `/XRefStm`, a stream that lists objects older readers are not to see, read after its table and
//! before `/Prev` (PDF 32000-1 §7.5.8.4). `lopdf` reads the newest section's stream alone, behind
//! the next older section, and not at all where there is no `/Prev`. Word saves such files, and
//! signing or editing one adds the section that hides its objects from `lopdf`.
//!
//! **An object a row at byte 0 stands in front of.** Quartz writes such rows, in use, for objects it
//! numbered and never wrote. `lopdf` reads past the header there and loads the file's first object
//! under its own number, over the copy a later revision put in its place: the page text a redaction
//! replaced, on 21 of 21 such files of a web crawl.
//!
//! [`Sections::read`] walks the chain by the standard's order. `open_bytes` refuses a document that
//! loaded a deleted object, and where `lopdf`'s table still says otherwise than the sections do,
//! [`Sections::reload`] has `lopdf` load the file again under one section that says what they say. A
//! section that cannot be read is refused, not passed over: past it nothing says what was deleted.
//!
//! Sections are read by `lopdf`'s own grammar wherever its API reaches: a cross-reference stream
//! and a table's trailer through [`lopdf::Reader::get_object`], a stream's rows through the decoder
//! `lopdf` applied at load. Only a table's rows, an object's `N G obj` header and where a dictionary
//! ends are read here, by the rules `lopdf` reads them with.

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use ethos_parser_core::EngineError;
use lopdf::content::{Content, Operation};
use lopdf::xref::{decode_xref_stream, Xref, XrefEntry, XrefType};
use lopdf::{Dictionary, Document, Object, ObjectId, Stream};

use crate::document::{load, map_lopdf_error};
use crate::opening::{read_at, Length, Lengths, Reads, Target};

/// What a section says of each number it names: where the object is, or `None` for a free entry.
pub(crate) type Mentions = HashMap<u32, Option<XrefEntry>>;

/// A file's cross-reference sections, read newest first.
pub(crate) struct Sections {
    /// What the newest section naming each number says of it.
    newest: Mentions,
    /// Every number whose newest entry is free and that an older section lists in use.
    pub(crate) deleted: BTreeSet<u32>,
    /// The table `lopdf` loads the file by.
    by_lopdf: Mentions,
    /// What opening the file may still read.
    reads: Cell<Reads>,
    /// The newest section's kind, which a copy of the file is written with.
    kind: XrefType,
    /// The newest section's dictionary.
    trailer: Dictionary,
}

/// How many other objects the one a `/Length` names may be read through. A length stored in an
/// object stream is read through that stream and the integer its own `/Length` names (PDF 32000-1
/// §7.5.7), so no file needs more than two. `lopdf` reads each on the stack: 1,024 fit a 2 MiB one
/// in a debug build.
pub(crate) const MAX_LENGTH_READS: usize = 16;

impl Sections {
    /// The sections of `bytes`, read before `lopdf` loads them. `lengths` is every `/Length` in
    /// the file.
    ///
    /// # Errors
    ///
    /// [`EngineError::Malformed`], naming the byte of a section that was not read, or that names
    /// one. [`EngineError::ResourceLimit`] for a section that decodes past its budget, or a file
    /// read past [`crate::budget::MAX_OPEN_READS`], and [`EngineError::Unsupported`] for one behind
    /// a filter `lopdf` does not decode.
    pub(crate) fn read(bytes: &[u8], lengths: &Lengths) -> Result<Self, EngineError> {
        let no_start = || EngineError::Malformed {
            what: "cross-reference section".into(),
            detail: "no `startxref` before the last `%%EOF` names one".into(),
        };
        let mut at = crate::xref::start(bytes).ok_or_else(no_start)?;
        let kind = match after(bytes, at, b"xref") {
            Some(_) => XrefType::CrossReferenceTable,
            None => XrefType::CrossReferenceStream,
        };
        // The table `lopdf` loads by at first, which reads the newest section's `/XRefStm` after
        // the section next older, and no other's.
        let (mut by_lopdf, mut behind) = (Mentions::new(), Mentions::new());
        let mut newest = Mentions::new();
        let mut deleted = BTreeSet::new();
        let mut first = None;
        let mut reads = Reads::of(bytes);
        let (mut seen, mut streams) = (HashSet::new(), HashSet::new());
        while seen.insert(at) {
            let unread = || EngineError::Malformed {
                what: "cross-reference section".into(),
                detail: format!(
                    "the section at byte {at}, or one it names, was not read, so what it deletes \
                     or replaces is not known"
                ),
            };
            let read = section(bytes, at, lengths, &mut reads)?;
            let (table, trailer) = read.ok_or_else(unread)?;
            let offset = |key: &[u8]| match trailer.get(key) {
                Err(_) | Ok(Object::Null) => Ok(None),
                Ok(o) => {
                    let offset = o.as_i64().ok().and_then(|o| usize::try_from(o).ok());
                    offset.map(Some).ok_or_else(unread)
                }
            };
            // Read as the section next older than its table, whose free entries it does not undo.
            // A stream read before has nothing to add.
            let hidden = match offset(b"XRefStm")? {
                Some(s) if streams.insert(s) => {
                    let hidden = section(bytes, s, lengths, &mut reads)?;
                    hidden.ok_or_else(unread)?.0
                }
                _ => Mentions::new(),
            };
            merge(&mut by_lopdf, &table);
            merge(&mut by_lopdf, &std::mem::take(&mut behind));
            if first.is_none() {
                behind.clone_from(&hidden);
            }
            for (number, entry) in table.into_iter().chain(hidden) {
                // Byte 0 is `%PDF-`: a row in use there places no object, and a reference to it is
                // null (PDF 32000-1 §7.3.10), as qpdf and pdf.js read it.
                let entry = entry.filter(|e| !matches!(e, XrefEntry::Normal { offset: 0, .. }));
                match (newest.get(&number), &entry) {
                    (None, _) => {
                        newest.insert(number, entry);
                    }
                    (Some(None), Some(_)) => {
                        deleted.insert(number);
                    }
                    _ => {}
                }
            }
            let prev = offset(b"Prev")?;
            first.get_or_insert(trailer);
            match prev {
                Some(prev) => at = prev,
                None => {
                    // `lopdf` reads no `/XRefStm` of a trailer without a `/Prev`.
                    behind.clear();
                    break;
                }
            }
        }
        merge(&mut by_lopdf, &behind);
        Ok(Self {
            newest,
            deleted,
            by_lopdf,
            reads: Cell::new(reads),
            kind,
            trailer: first.unwrap_or_default(),
        })
    }

    /// Whether the sections list the object `id` in use.
    pub(crate) fn list(&self, id: ObjectId) -> bool {
        match self.newest.get(&id.0) {
            Some(Some(XrefEntry::Normal { generation, .. })) => *generation == id.1,
            Some(Some(_)) => id.1 == 0,
            _ => false,
        }
    }

    /// Whether `table`, by which `lopdf` loaded `bytes`, places every object where the sections
    /// place it, and no other. A row at byte 0 places the file's first object, whatever its number.
    pub(crate) fn agree_with(&self, table: &Xref, bytes: &[u8]) -> bool {
        use XrefEntry::{Compressed, Normal};
        let same = |a: &XrefEntry, b: &XrefEntry| match (a, b) {
            (Normal { offset: a, .. }, Normal { offset: b, .. }) => a == b,
            (Compressed { container: a, .. }, Compressed { container: b, .. }) => a == b,
            _ => false,
        };
        let placed = |number, entry| table.get(number).is_some_and(|e| same(e, entry));
        let at_zero = |e: &&XrefEntry| matches!(e, Normal { offset: 0, .. });
        let at_zero = table.entries.values().filter(at_zero).count();
        let first_is_newest = || {
            let offset = u32::try_from(space(bytes, 0)).ok()?;
            let (number, generation) = object_id_at(bytes, 0)?;
            let entry = self.newest.get(&number)?.as_ref()?;
            same(entry, &Normal { offset, generation }).then_some(())
        };
        in_use(&self.newest).count() + at_zero == table.entries.len()
            && (at_zero == 0 || first_is_newest().is_some())
            && in_use(&self.newest).all(|(number, entry)| placed(number, entry))
    }

    /// `bytes`, whose sections these are, loaded as `lopdf` reads them.
    ///
    /// # Errors
    ///
    /// As [`Sections::reload`].
    pub(crate) fn load(&self, bytes: &[u8], lengths: &Lengths) -> Result<Document, EngineError> {
        self.load_by(&self.by_lopdf, false, bytes, lengths)
    }

    /// `bytes` loaded under what the sections say.
    ///
    /// # Errors
    ///
    /// As `lopdf`'s load, [`EngineError::ResourceLimit`] for a file read past
    /// [`crate::budget::MAX_OPEN_READS`], and [`EngineError::Malformed`] for a `/Length` `lopdf`
    /// would follow until its stack overflows, which no `Result` survives.
    pub(crate) fn reload(&self, bytes: &[u8], lengths: &Lengths) -> Result<Document, EngineError> {
        self.load_by(&self.newest, true, bytes, lengths)
    }

    /// `bytes` loaded by `table`: `lopdf`'s own, or where `restated` another. What it reads is
    /// taken from what opening the file may still read, however often it is loaded.
    fn load_by(
        &self,
        table: &Mentions,
        restated: bool,
        bytes: &[u8],
        lengths: &Lengths,
    ) -> Result<Document, EngineError> {
        let mut reads = self.reads.get();
        let encrypted = self.trailer.has(b"Encrypt");
        // `lopdf` unpacks an object stream each time it reads a stream whose `/Length` is in one,
        // and every object stream of an encrypted file, uncounted. It is given no row of an object
        // in one then: 23 of 7,199 files.
        let length_held = |length: &Length| match length {
            Length::In(number) => matches!(table.get(number), Some(Some(e)) if e.is_compressed()),
            Length::Bytes(_) => false,
        };
        let placed_only = encrypted || lengths.values().any(length_held);
        let copy = (restated || placed_only).then(|| self.stated(table, placed_only, bytes));
        let copy = copy.transpose()?;
        // Counted in what `lopdf` is given: an object open at the end of the file runs on into the
        // section behind it.
        let given = copy.as_deref().unwrap_or(bytes);
        let fits = reads.place(given, bytes.len(), lengths, table, encrypted)?;
        // `lopdf` may be given a copy that ends in a section of its own, so a file whose end it
        // finds no `startxref` in, as it searches (`reader.rs`, `get_xref_start`), is refused here.
        if !ends_in_a_start(bytes) {
            // As `lopdf` words it, which exports no way to make that error.
            return Err(EngineError::Malformed {
                what: "pdf structure".into(),
                detail: "failed parsing cross reference table: invalid start value".into(),
            });
        }
        if !fits {
            // The newest entries hold no row at byte 0, so this does not come back here.
            return self.reload(bytes, lengths);
        }
        let mut doc = load(copy.as_deref().unwrap_or(bytes))?;
        doc.reference_table.cross_reference_type = self.kind;
        if placed_only {
            for (number, entry) in in_use(table).filter(|(_, entry)| entry.is_compressed()) {
                doc.reference_table.insert(number, entry.clone());
            }
            // As `lopdf` refuses a table whose size its highest number does not fit.
            doc.max_id = doc.reference_table.max_id();
            if doc.max_id == u32::MAX {
                return Err(EngineError::Malformed {
                    what: "pdf structure".into(),
                    detail: "couldn't parse input: invalid cross reference table".into(),
                });
            }
        }
        if placed_only && !restated {
            // The trailer's strings as the file writes them, where `stated` wrote them in hex. A
            // reload keeps them in hex, as it did before (decision #207).
            for (key, value) in self.trailer.iter() {
                if doc.trailer.has(key) {
                    doc.trailer.set(key.clone(), value.clone());
                }
            }
        }
        reads.finish(&mut doc, bytes, table)?;
        self.reads.set(reads);
        Ok(doc)
    }

    /// `bytes`, then one cross-reference stream that states `table`, or of it only what is at an
    /// offset where `placed_only`, with the newest section's trailer and no `/Prev`. No byte of the
    /// file moves, so every offset holds.
    fn stated(
        &self,
        table: &Mentions,
        placed_only: bool,
        bytes: &[u8],
    ) -> Result<Vec<u8>, EngineError> {
        let (mut index, mut rows) = (Vec::new(), Vec::new());
        let mut stated: Vec<_> = in_use(table)
            .filter(|(_, entry)| !placed_only || entry.is_normal())
            .collect();
        stated.sort_unstable_by_key(|(number, _)| *number);
        for run in stated.chunk_by(|(a, _), (b, _)| a + 1 == *b) {
            index.extend([i64::from(run[0].0).into(), (run.len() as i64).into()]);
            let run = run.iter();
            rows.extend(run.flat_map(|&(_, entry)| {
                // An offset past the file would lead into this section, which `lopdf` would read
                // whole for each such row: 5,000 of them took 267 MB.
                let entry = match *entry {
                    XrefEntry::Normal { offset, .. } if offset as usize >= bytes.len() => {
                        &XrefEntry::Normal {
                            offset: u32::MAX,
                            generation: 0,
                        }
                    }
                    _ => entry,
                };
                entry.encode_for_xref_stream(&[1, 4, 2])
            }));
        }
        let mut trailer = self.trailer.clone();
        for key in [b"Prev".as_slice(), b"Filter", b"DecodeParms"] {
            trailer.remove(key);
        }
        trailer.iter_mut().for_each(|(_, value)| in_hex(value));
        trailer.set("W", vec![1.into(), 4.into(), 2.into()]);
        trailer.set("Index", Object::Array(index));
        let section = Object::Stream(Stream::new(trailer, rows));
        // `lopdf` exports no writer of one object, so it is written as an operator's operand.
        let operations = vec![Operation::new("endobj", vec![section])];
        let section = Content { operations }.encode().map_err(map_lopdf_error)?;
        // Behind a byte no value or white space takes, so that nothing the file holds runs on into
        // the section: a row at its last blank would read it whole.
        let end = format!("\nstartxref\n{}\n%%EOF\n", bytes.len() + 3);
        Ok([bytes, b"\nx\n0 0 obj ", &section, end.as_bytes()].concat())
    }
}

/// Whether `lopdf` finds a `startxref` where it looks, in the 25 bytes before the last `%%EOF` in
/// the last 512 of the file (`reader.rs`, `get_xref_start`), written as it reads one
/// (`parser/mod.rs`, `xref_start`): `startxref`, a space at most, a line end, the offset between
/// spaces, a line end and `%%EOF`.
fn ends_in_a_start(bytes: &[u8]) -> bool {
    let last = |bytes: &[u8], what: &[u8]| bytes.windows(what.len()).rposition(|w| w == what);
    let tail = bytes.len().saturating_sub(512);
    let spaces = |i: usize| i + bytes[i..].iter().take_while(|&&c| c == b' ').count();
    let start = || {
        let eof = tail + last(&bytes[tail..], b"%%EOF")?;
        let from = eof.checked_sub(25).filter(|&from| from > 0)?;
        let i = after(
            bytes,
            from + last(&bytes[from..eof], b"startxref")?,
            b"startxref",
        )?;
        let i = eol(bytes, i + usize::from(bytes.get(i) == Some(&b' ')))?;
        let i = spaces(i);
        let (_, i) = uint(
            bytes,
            i + usize::from(matches!(bytes.get(i), Some(b'+' | b'-'))),
        )?;
        after(bytes, eol(bytes, spaces(i))?, b"%%EOF")
    };
    start().is_some()
}

/// Every number `table` lists in use.
fn in_use(table: &Mentions) -> impl Iterator<Item = (u32, &XrefEntry)> {
    let entries = table.iter();
    entries.filter_map(|(&number, entry)| Some((number, entry.as_ref()?)))
}

/// Add what `said` lists in use and `table` does not, as `lopdf` merges an older section.
fn merge(table: &mut Mentions, said: &Mentions) {
    for (&number, entry) in said.iter().filter(|(_, entry)| entry.is_some()) {
        table.entry(number).or_insert_with(|| entry.clone());
    }
}

/// What `lopdf`, loading by `table`, finds at each object a `/Length` names and what reading it
/// costs, or the refusal of one it reads through more than [`MAX_LENGTH_READS`] others (decision
/// #208).
///
/// `lopdf` resolves an indirect `/Length` while it reads the stream, on the stack. It stops at an
/// object it is already reading, but 0.44 starts that list anew at each object stream
/// (`reader.rs`, `get_compressed_object`): one that holds its own length is followed for ever.
///
/// `bytes` may be a copy of the file that goes on past `end`, where the file ends: nothing there is
/// read.
pub(crate) fn lengths_end(
    bytes: &[u8],
    end: usize,
    lengths: &Lengths,
    table: &Mentions,
    reads: &mut Reads,
) -> Result<HashMap<u32, Target>, EngineError> {
    let lengths_in = lengths.values().filter_map(|length| match length {
        Length::In(number) => Some(*number),
        Length::Bytes(_) => None,
    });
    let lengths_in: BTreeSet<u32> = lengths_in.collect();
    // The integer at an offset, or the object that the `/Length` of the stream there names.
    let says = |offset: usize| {
        let written = bytes.get(offset..)?;
        let says = match object(written)? {
            Object::Integer(length) => Length::Bytes(usize::try_from(length).ok()?),
            Object::Stream(stream) => {
                let length = stream.dict.get(b"Length").ok()?;
                Length::In(length.as_reference().ok()?.0)
            }
            _ => return None,
        };
        Some((object_id_at(written, 0)?, says))
    };
    let (mut read, mut targets) = (HashMap::new(), HashMap::new());
    for length in lengths_in {
        let mut target = Target::default();
        let (mut number, mut reading, mut through) = (length, Vec::new(), 0);
        // What is read behind an object stream is counted where the engine unpacks it.
        let mut packed = false;
        while !reading.contains(&number) {
            reading.push(number);
            number = match table.get(&number) {
                Some(Some(XrefEntry::Compressed { container, .. })) => {
                    reading.clear();
                    packed = true;
                    *container
                }
                Some(&Some(XrefEntry::Normal { offset, generation }))
                    if (offset as usize) < end =>
                {
                    let (cost, says) = match read.get(&offset) {
                        Some(&read) => read,
                        None => {
                            let at = offset as usize;
                            let cost = read_at(bytes, at, lengths, &HashMap::new());
                            reads.take(cost)?;
                            *read.entry(offset).or_insert((cost, says(at)))
                        }
                    };
                    if !packed {
                        target.reads = target.reads.saturating_add(cost);
                    }
                    match says {
                        // `lopdf` reads no object whose header states another.
                        Some((id, Length::In(next))) if id == (number, generation) => {
                            // Its data is as long as the next one says, at most the rest of the
                            // file, which is counted.
                            if !packed {
                                target.reads = target.reads.saturating_add(bytes.len());
                            }
                            next
                        }
                        Some((id, Length::Bytes(says))) if id == (length, generation) => {
                            target.length = Some(says);
                            break;
                        }
                        _ => break,
                    }
                }
                _ => break,
            };
            through += 1;
            if through > MAX_LENGTH_READS {
                return Err(EngineError::Malformed {
                    what: "pdf object".into(),
                    detail: format!(
                        "object {length}, which a /Length names, is read through more than \
                         {MAX_LENGTH_READS} others"
                    ),
                });
            }
        }
        targets.insert(length, target);
    }
    Ok(targets)
}

/// Every string of `object` set to be written in hexadecimal: `lopdf` writes a literal one in time
/// quadratic in what it escapes, and its balanced parentheses nested deeper than it reads them.
fn in_hex(object: &mut Object) {
    match object {
        Object::String(_, format) => *format = lopdf::StringFormat::Hexadecimal,
        Object::Array(items) => items.iter_mut().for_each(in_hex),
        Object::Dictionary(dict) => dict.iter_mut().for_each(|(_, value)| in_hex(value)),
        _ => {}
    }
}

/// The indirect object `bytes` start with, as `lopdf` reads one before it has a table: an
/// indirect `/Length` does not resolve, at load either.
pub(crate) fn object(bytes: &[u8]) -> Option<Object> {
    let id = object_id_at(bytes, 0)?;
    let mut reader = lopdf::Reader {
        buffer: bytes,
        document: lopdf::Document::new(),
        encryption_state: None,
        raw_objects: BTreeMap::new(),
        password: None,
        strict: false,
        max_decompressed_size: None,
    };
    let entry = XrefEntry::Normal {
        offset: 0,
        generation: id.1,
    };
    reader.document.reference_table.insert(id.0, entry);
    reader.get_object(id, &mut HashSet::new()).ok()
}

/// What one section says and its dictionary, its `/XRefStm` not followed.
fn section(
    bytes: &[u8],
    at: usize,
    lengths: &Lengths,
    reads: &mut Reads,
) -> Result<Option<(Mentions, Dictionary)>, EngineError> {
    let section = bytes.get(at..).unwrap_or_default();
    match section.strip_prefix(b"xref") {
        Some(rows) => Ok(table(rows)),
        None => {
            reads.take(read_at(bytes, at, lengths, &HashMap::new()))?;
            stream(section, reads).transpose()
        }
    }
}

/// A table's rows and trailer, by `lopdf`'s rule (`parser/mod.rs` `xref`): after `xref`,
/// subsections of `first count`, rows of `offset generation n|f` ending ` \r`, ` \n` or `\r\n`,
/// white space and comments, then `trailer` and its dictionary. Of two rows for one number the
/// last in use stands, as `lopdf` keeps it.
fn table(bytes: &[u8]) -> Option<(Mentions, Dictionary)> {
    let mut i = eol(bytes, usize::from(bytes.first() == Some(&b' ')))?;
    let mut mentions = Mentions::new();
    while let Some((first, j)) = uint(bytes, i) {
        let (_, j) = uint(bytes, after(bytes, j, b" ")?)?;
        i = eol(bytes, j + usize::from(bytes.get(j) == Some(&b' ')))?;
        let mut number = first;
        while let Some((entry, next)) = row(bytes, i) {
            let said = mentions.entry(u32::try_from(number).ok()?).or_default();
            if entry.is_some() {
                *said = entry;
            }
            number += 1;
            i = next;
        }
    }
    let start = space(bytes, after(bytes, space(bytes, i), b"trailer")?);
    let end = crate::document::dictionary_end(bytes, start)?;
    match object(&[b"1 0 obj ", &bytes[start..end]].concat())? {
        Object::Dictionary(trailer) => Some((mentions, trailer)),
        _ => None,
    }
}

/// One table row: `offset generation n|f`, then ` \r`, ` \n` or `\r\n`. A row in use under a
/// generation no reference can name, past 65535, holds nothing a reader can reach: read as free,
/// so an older section's row for its number is not live either. `lopdf` leaves it out.
fn row(bytes: &[u8], i: usize) -> Option<(Option<XrefEntry>, usize)> {
    let (offset, j) = uint(bytes, i)?;
    let (generation, j) = uint(bytes, after(bytes, j, b" ")?)?;
    let j = after(bytes, j, b" ")?;
    let offset = u32::try_from(offset).ok()?;
    let entry = match bytes.get(j)? {
        b'n' => u16::try_from(generation)
            .ok()
            .map(|generation| XrefEntry::Normal { offset, generation }),
        b'f' => None,
        _ => return None,
    };
    match bytes.get(j + 1..j + 3)? {
        b" \r" | b" \n" | b"\r\n" => Some((entry, j + 3)),
        _ => None,
    }
}

/// The rows and dictionary of the cross-reference stream `bytes` start with, by the decoder
/// `lopdf` reads it with at load, which names the rows in use: every other number it covers is
/// free.
fn stream(bytes: &[u8], reads: &mut Reads) -> Option<Result<(Mentions, Dictionary), EngineError>> {
    let Object::Stream(mut stream) = object(bytes)? else {
        return None;
    };
    let ints = |key: &[u8]| -> Option<Vec<i64>> {
        let array = stream.dict.get(key).ok()?.as_array().ok()?;
        array.iter().map(|o| o.as_i64().ok()).collect()
    };
    // `lopdf` reads a stream of no width as every row in use at byte 0: not read here.
    if ints(b"W")?.iter().take(3).all(|&w| w == 0) {
        return None;
    }
    let size = stream.dict.get(b"Size").and_then(Object::as_i64).ok()?;
    let index = ints(b"Index").unwrap_or_else(|| vec![0, size]);
    let rows = index
        .chunks_exact(2)
        .filter_map(|pair| usize::try_from(pair[1]).ok());
    let rows = rows.fold(0, usize::saturating_add);
    // A row is kept in up to three tables here and one in `lopdf`, whatever its width.
    match reads
        .take(rows.saturating_mul(4))
        .and_then(|()| reads.decode(&mut stream))
    {
        Err(e) => return Some(Err(e)),
        Ok(Err(e)) => match map_lopdf_error(e) {
            e @ (EngineError::ResourceLimit { .. } | EngineError::Unsupported { .. }) => {
                return Some(Err(e))
            }
            // Not read, and the caller names the section.
            _ => return None,
        },
        Ok(Ok(())) => {}
    }
    let (in_use, dict) = decode_xref_stream(stream).ok()?;
    let mut mentions: Mentions = index
        .chunks_exact(2)
        .flat_map(|pair| pair[0]..pair[0].saturating_add(pair[1]))
        .map(|number| (number as u32, None))
        .collect();
    mentions.extend(
        in_use
            .entries
            .into_iter()
            .map(|(n, entry)| (n, Some(entry))),
    );
    Some(Ok((mentions, dict)))
}

/// The `N G` of the indirect object at `at`, by `lopdf`'s rule: `space`, then `N`, `space`, `G`,
/// `space`, `obj`.
fn object_id_at(bytes: &[u8], at: usize) -> Option<lopdf::ObjectId> {
    Some(header(bytes, at)?.0)
}

/// [`object_id_at`], and where that header ends.
pub(crate) fn header(bytes: &[u8], at: usize) -> Option<(lopdf::ObjectId, usize)> {
    let (number, i) = uint(bytes, space(bytes, at))?;
    let (generation, i) = uint(bytes, space(bytes, i))?;
    let i = after(bytes, space(bytes, i), b"obj")?;
    let id = (u32::try_from(number).ok()?, u16::try_from(generation).ok()?);
    Some((id, i))
}

/// `lopdf`'s `space`: white space and `%` comments, a comment running to its end of line.
pub(crate) fn space(bytes: &[u8], mut i: usize) -> usize {
    loop {
        match bytes.get(i) {
            Some(b' ' | b'\t' | b'\n' | b'\r' | b'\0' | b'\x0c') => i += 1,
            Some(b'%') => match bytes[i..].iter().position(|c| matches!(c, b'\r' | b'\n')) {
                Some(end) => i += end,
                None => return i,
            },
            _ => return i,
        }
    }
}

/// The leading ASCII digits at `i` as a number, and where they end.
pub(crate) fn uint(bytes: &[u8], i: usize) -> Option<(u64, usize)> {
    let digits = bytes
        .get(i..)?
        .iter()
        .take_while(|c| c.is_ascii_digit())
        .count();
    let value = std::str::from_utf8(&bytes[i..i + digits])
        .ok()?
        .parse()
        .ok()?;
    Some((value, i + digits))
}

/// Where `token` ends, if it starts at `i`.
pub(crate) fn after(bytes: &[u8], i: usize, token: &[u8]) -> Option<usize> {
    bytes
        .get(i..)?
        .starts_with(token)
        .then_some(i + token.len())
}

/// `lopdf`'s `eol`: `\r\n`, `\n` or `\r`.
pub(crate) fn eol(bytes: &[u8], i: usize) -> Option<usize> {
    let ends = [b"\r\n".as_slice(), b"\n", b"\r"];
    ends.iter().find_map(|end| after(bytes, i, end))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **No row of the file leads into the section of the copy `lopdf` is given** (decision #209).
    /// The copy goes on past the file's end with a section of its own, and `lopdf` would read that
    /// section whole for each row that leads there: one past the end, or one in the white space or
    /// the comment the file ends with, which `lopdf` passes over.
    #[test]
    fn no_row_leads_into_the_section_of_its_copy() {
        let mut bytes = b"%PDF-1.7\n1 0 obj\n<< /Type /Catalog >>\nendobj\n".to_vec();
        let at = bytes.len();
        let table = |end: usize| {
            // The last line, `%%EOF` and its line end, and past the end: where the section starts,
            // and where its object does.
            let rows: String = [end - 6, end - 1, end, end + 3]
                .iter()
                .map(|offset| format!("{offset:010} 00000 n \n"))
                .collect();
            format!(
                "xref\n0 6\n0000000000 65535 f \n0000000009 00000 n \n{rows}trailer\n\
                 << /Size 6 /Root 1 0 R >>\nstartxref\n{at}\n%%EOF\n"
            )
        };
        let end = at + table(6).len();
        bytes.extend(table(end).into_bytes());
        let sections = Sections::read(&bytes, &Lengths::new()).expect("its sections");
        let copy = sections.stated(&sections.newest, false, &bytes);
        let doc = lopdf::Document::load_mem(&copy.expect("a copy")).expect("lopdf loads it");
        let loaded: Vec<_> = doc.objects.keys().collect();
        assert_eq!(loaded, [&(1, 0)]);
    }
}
