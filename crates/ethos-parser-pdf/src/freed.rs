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

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use ethos_parser_core::EngineError;
use lopdf::content::{Content, Operation};
use lopdf::xref::{decode_xref_stream_with_limit, Xref, XrefEntry};
use lopdf::{Dictionary, Object, ObjectId, Stream};

use crate::document::{load, map_lopdf_error};

/// What a section says of each number it names: where the object is, or `None` for a free entry.
type Mentions = HashMap<u32, Option<XrefEntry>>;

/// A file's cross-reference sections, read newest first.
pub(crate) struct Sections {
    /// What the newest section naming each number says of it.
    newest: Mentions,
    /// Every number whose newest entry is free and that an older section lists in use.
    pub(crate) deleted: BTreeSet<u32>,
    /// The first object in use whose newest copy, at an offset, cannot be read and whose older one
    /// an object stream holds, where `lopdf` keeps that one.
    pub(crate) lost: Option<ObjectId>,
    /// The newest section's dictionary.
    trailer: Dictionary,
}

/// How many other objects the one a `/Length` names may be read through. A length stored in an
/// object stream is read through that stream and the integer its own `/Length` names (PDF 32000-1
/// §7.5.7), so no file needs more than two. `lopdf` reads each on the stack: 1,024 fit a 2 MiB one
/// in a debug build.
const MAX_LENGTH_READS: usize = 16;

impl Sections {
    /// The sections of `bytes`, read before `lopdf` loads them. `lengths` is every number a
    /// `/Length` in them names.
    ///
    /// # Errors
    ///
    /// [`EngineError::Malformed`], naming the byte of a section that was not read, or that names
    /// one, or a `/Length` `lopdf` would follow until its stack overflows, which no `Result`
    /// survives. [`EngineError::ResourceLimit`] for a section that decodes past its budget, and
    /// [`EngineError::Unsupported`] for one behind a filter `lopdf` does not decode.
    pub(crate) fn read(bytes: &[u8], lengths: &BTreeSet<u32>) -> Result<Self, EngineError> {
        let no_start = || EngineError::Malformed {
            what: "cross-reference section".into(),
            detail: "no `startxref` before the last `%%EOF` names one".into(),
        };
        let mut at = crate::xref::start(bytes).ok_or_else(no_start)?;
        // The table `lopdf` loads by at first, which reads the newest section's `/XRefStm` after the
        // section next older, and no other's.
        let (mut by_lopdf, mut behind) = (Mentions::new(), Mentions::new());
        let mut newest = Mentions::new();
        let (mut deleted, mut moved) = (BTreeSet::new(), BTreeSet::new());
        let mut first = None;
        let (mut seen, mut streams) = (HashSet::new(), HashSet::new());
        while seen.insert(at) {
            let unread = || EngineError::Malformed {
                what: "cross-reference section".into(),
                detail: format!(
                    "the section at byte {at}, or one it names, was not read, so what it deletes \
                     or replaces is not known"
                ),
            };
            let (table, trailer) = section(bytes, at)?.ok_or_else(unread)?;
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
                Some(s) if streams.insert(s) => section(bytes, s)?.ok_or_else(unread)?.0,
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
                    (Some(Some(XrefEntry::Normal { .. })), Some(XrefEntry::Compressed { .. })) => {
                        moved.insert(number);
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
        // [`Sections::reload`] loads by the newest entries.
        lengths_end(bytes, lengths, [&by_lopdf, &newest])?;
        // Where `lopdf` cannot read the newer copy, at an offset, it keeps the older one that an
        // object stream still holds.
        let lost = moved.into_iter().find_map(|number| {
            let Some(XrefEntry::Normal { offset, generation }) = newest.get(&number)? else {
                return None;
            };
            let id = (number, *generation);
            let written = bytes.get(*offset as usize..).unwrap_or_default();
            let read = object_id_at(written, 0) == Some(id) && object(written).is_some();
            (!read).then_some(id)
        });
        Ok(Self {
            newest,
            deleted,
            lost,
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
        self.in_use().count() + at_zero == table.entries.len()
            && (at_zero == 0 || first_is_newest().is_some())
            && self.in_use().all(|(number, entry)| placed(number, entry))
    }

    fn in_use(&self) -> impl Iterator<Item = (u32, &XrefEntry)> {
        let entries = self.newest.iter();
        entries.filter_map(|(&number, entry)| Some((number, entry.as_ref()?)))
    }

    /// `bytes` loaded by `lopdf` under what the sections say: `bytes`, then one cross-reference
    /// stream that states it, with the newest section's trailer and no `/Prev`. No byte of the file
    /// moves, so every offset holds.
    ///
    /// # Errors
    ///
    /// As `lopdf`'s load.
    pub(crate) fn reload(&self, bytes: &[u8]) -> Result<lopdf::Document, EngineError> {
        let (mut index, mut rows) = (Vec::new(), Vec::new());
        for (number, entry) in self.in_use() {
            index.extend([i64::from(number).into(), 1.into()]);
            rows.extend(entry.encode_for_xref_stream(&[1, 4, 2]));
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
        let end = format!("\nstartxref\n{}\n%%EOF\n", bytes.len() + 1);
        load(&[bytes, b"\n0 0 obj ", &section, end.as_bytes()].concat())
    }
}

/// Add what `said` lists in use and `table` does not, as `lopdf` merges an older section.
fn merge(table: &mut Mentions, said: &Mentions) {
    for (&number, entry) in said.iter().filter(|(_, entry)| entry.is_some()) {
        table.entry(number).or_insert_with(|| entry.clone());
    }
}

/// Refuse a `/Length` that `lopdf`, loading by one of `tables`, reads through more than
/// [`MAX_LENGTH_READS`] other objects (decision #208). `lengths` is every number one names.
///
/// `lopdf` resolves an indirect `/Length` while it reads the stream. It stops at an object it is
/// already reading, but 0.44 starts that list anew at each object stream (`reader.rs`,
/// `get_compressed_object`): one that holds its own length is followed for ever.
fn lengths_end(
    bytes: &[u8],
    lengths: &BTreeSet<u32>,
    tables: [&Mentions; 2],
) -> Result<(), EngineError> {
    // The stream at an offset, where one is, and the object its `/Length` names.
    let stream_at = |offset: u32| {
        let written = bytes.get(offset as usize..)?;
        let stream = object(written)?;
        let length = stream.as_stream().ok()?.dict.get(b"Length").ok()?;
        Some((object_id_at(written, 0)?, length.as_reference().ok()?.0))
    };
    let mut streams = HashMap::new();
    for (table, &length) in tables
        .iter()
        .flat_map(|table| lengths.iter().map(move |length| (table, length)))
    {
        let (mut number, mut reading, mut reads) = (length, Vec::new(), 0);
        while !reading.contains(&number) {
            reading.push(number);
            number = match table.get(&number) {
                Some(Some(XrefEntry::Compressed { container, .. })) => {
                    reading.clear();
                    *container
                }
                Some(&Some(XrefEntry::Normal { offset, generation })) => {
                    match *streams.entry(offset).or_insert_with(|| stream_at(offset)) {
                        Some((id, next)) if id == (number, generation) => next,
                        // `lopdf` reads no object whose header states another.
                        _ => break,
                    }
                }
                _ => break,
            };
            reads += 1;
            if reads > MAX_LENGTH_READS {
                return Err(EngineError::Malformed {
                    what: "pdf object".into(),
                    detail: format!(
                        "object {length}, which a /Length names, is read through more than \
                         {MAX_LENGTH_READS} others"
                    ),
                });
            }
        }
    }
    Ok(())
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
fn object(bytes: &[u8]) -> Option<Object> {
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
fn section(bytes: &[u8], at: usize) -> Result<Option<(Mentions, Dictionary)>, EngineError> {
    let section = bytes.get(at..).unwrap_or_default();
    match section.strip_prefix(b"xref") {
        Some(rows) => Ok(table(rows)),
        None => stream(section).transpose(),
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
    let trailer = &bytes[start..crate::document::dictionary_end(bytes, start)?];
    match object(&[b"1 0 obj ", trailer].concat())? {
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
/// `lopdf` reads it with at load, which names the rows in use: every other number it covers is free.
fn stream(bytes: &[u8]) -> Option<Result<(Mentions, Dictionary), EngineError>> {
    let Object::Stream(stream) = object(bytes)? else {
        return None;
    };
    let ints = |key: &[u8]| -> Option<Vec<i64>> {
        let array = stream.dict.get(key).ok()?.as_array().ok()?;
        array.iter().map(|o| o.as_i64().ok()).collect()
    };
    // A row of no width takes no byte, so nothing would bound how many the stream states.
    if ints(b"W")?.iter().take(3).all(|&w| w == 0) {
        return None;
    }
    let size = stream.dict.get(b"Size").and_then(Object::as_i64).ok()?;
    let index = ints(b"Index").unwrap_or_else(|| vec![0, size]);
    let limit = Some(crate::budget::MAX_DECODED_BYTES);
    let (in_use, dict) = match decode_xref_stream_with_limit(stream, limit).map_err(map_lopdf_error)
    {
        Ok(read) => read,
        Err(e @ (EngineError::ResourceLimit { .. } | EngineError::Unsupported { .. })) => {
            return Some(Err(e))
        }
        // Not read, and the caller names the section.
        Err(_) => return None,
    };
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
    let (number, i) = uint(bytes, space(bytes, at))?;
    let (generation, i) = uint(bytes, space(bytes, i))?;
    after(bytes, space(bytes, i), b"obj")?;
    Some((u32::try_from(number).ok()?, u16::try_from(generation).ok()?))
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
