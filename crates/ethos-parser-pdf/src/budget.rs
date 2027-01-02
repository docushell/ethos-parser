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

//! What reading one document may cost, as ceilings that depend only on the document (review
//! 2026-09-25).
//!
//! Deflate expands up to about 1,032:1, and a content operation costs about 620 bytes once decoded
//! — the reader's own token and `lopdf`'s operation, both alive while a page is read. So 4.7 KB of
//! `0 w` reached 651 MiB on one page, 17 KB reached 2.6 GB, and pages read in parallel multiplied
//! either by the host's cores: four pages sharing one stream took 788 MiB on one thread and 2,893
//! MiB on four. Every limit below is a named refusal where that was an out-of-memory kill.
//!
//! **Set from a census of 1,294 real PDFs** (3,370 pages: the gate set, gate-zero, the engine
//! fixtures, opendataloader-bench and a private corpus), each far above what the census holds:
//!
//! | ceiling | the census's largest | margin |
//! |---|---:|---:|
//! | [`MAX_DECODED_BYTES`], one stream or one page's content | 4.2 MB | 16x |
//! | [`MAX_PAGE_OPERATIONS`] | 753,514 | 1.4x |
//! | tokens, [`MAX_PAGE_OPERATIONS`] x [`OPERAND_TOKENS_PER_OPERATION`] | 1,916,015 | 4.4x |
//! | [`MAX_DOCUMENT_OPERATIONS`], as [`content_cost`] | 5,792,679 | 5.8x |
//! | [`MAX_DOCUMENT_CONTENT_BYTES`] | 58 MB | 18x |
//! | [`MAX_OPEN_READS`], times the file's size | 7.9 | 4x |
//! | [`MAX_PREDICTOR_ROW`], which is not decoded | 15.5 KB | 67x |
//! | shown text, [`SHOWN_BYTES_PER_OPERATION`], as operations one page's text costs | 13,101 | 80x |
//! | kept text, [`KEPT_TEXT_PER_FILE_BYTE`], for each byte of the file | 0.99 | 4x |
//!
//! The last four come from later censuses, of 7,199 files and of 6,222 (decision #211), and the
//! rows on content operations and tokens from one of 7,209 (decision #210), which found a page far
//! denser than the first census's 166,960 operations.
//!
//! Constants, not profile fields: a caller cannot move them, so `parser_version` is their identity,
//! as it is `zip::MAX_INFLATED_BYTES`'s in the office reader.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};

use ethos_parser_core::EngineError;
use lopdf::Object;

/// A ceiling on the bytes one stream decodes to, and on one page's content streams together.
pub(crate) const MAX_DECODED_BYTES: usize = 64 * 1024 * 1024;

/// How many times its own size opening a file may read (decision #209): each object a
/// cross-reference row leads to, the object each `/Length` names, what cross-reference and object
/// streams decode to, and four for each row of a cross-reference stream. A process takes at most
/// about 115 bytes of memory for each byte counted. Of 7,199 files, the most any needs is 7.9.
pub(crate) const MAX_OPEN_READS: usize = 32;

/// What opening any file may read beside that, for small forms: a made one of 7.6 KB, 25 rows of
/// country lists, reads 37 times its size and takes 15 MB.
pub(crate) const FREE_OPEN_READS: usize = 1 << 20;

/// A ceiling on the bytes of one row a PNG predictor undoes. `lopdf` 0.44 fills two rows before it
/// reads any data, so 385 bytes took 2 GB (decision #209). The widest row in the 7,199 files is
/// 15.5 KB. A stream with a wider one is read as one that did not decode, not refused by name.
const MAX_PREDICTOR_ROW: usize = 1 << 20;

/// A ceiling on what one page's content costs ([`content_cost`]), counted as it is tokenised,
/// before `lopdf` builds its larger copy. The densest page of 7,209 real files holds 753,514
/// operations, in a file that takes 745 MB to extract. A page of `0 w` at the ceiling takes 646 MB.
pub(crate) const MAX_PAGE_OPERATIONS: usize = 1 << 20;

/// How many operand tokens content may hold for each operation it may hold (decision #210). A
/// token is each number, name, boolean, null and reference, each array's two brackets, each
/// dictionary's two delimiters and each dictionary key; a string counts four. `lopdf` keeps a
/// token in at most about 390 bytes: an object is 120, and an empty array, two tokens, about 750,
/// since `nom`'s `many0` makes room for four objects in it. The engine keeps about 1 KB beside
/// each string a `TJ` array shows. So a page holds at most 8,388,608, 4.4 times the 1,916,015 of
/// the densest page of 7,209 real files, whose file takes 488 MB to extract, and a page at the
/// ceiling takes at most about 3.3 GB, or 3.8 GB with its operations at theirs too.
pub(crate) const OPERAND_TOKENS_PER_OPERATION: usize = 8;

/// What holding `operations` that carry `tokens` operand tokens costs, in operations: the more of
/// the operations and one for every [`OPERAND_TOKENS_PER_OPERATION`] tokens. Every allowance and
/// ceiling on operations is one on this, so each bounds operands too. Real pages reach about 15
/// tokens an operation; the costliest, 753,514, is bounded by its operations.
pub(crate) fn content_cost(operations: usize, tokens: usize) -> usize {
    operations.max(tokens.div_ceil(OPERAND_TOKENS_PER_OPERATION))
}

/// Pages costing more than this ([`content_cost`]) are not read in parallel with the others: they
/// are left, and read afterwards one at a time, so a document of dense pages costs one dense page
/// whatever the host's core count. 51 pages of 1,630 real files are this dense; the text a page
/// shows counts toward it (decision #211), which makes one page of 6,222 files this dense.
pub(crate) const HEAVY_PAGE_OPERATIONS: usize = 1 << 16;

/// A ceiling on what one reading of a document's pages costs ([`content_cost`]), every page
/// together. Pages may share one content stream, so without it a 5 KB file of a thousand pages each
/// drawing one dense stream is read a thousand times.
pub(crate) const MAX_DOCUMENT_OPERATIONS: u64 = 1 << 25;

/// A ceiling on the content bytes one reading of a document's pages decodes, every page together.
pub(crate) const MAX_DOCUMENT_CONTENT_BYTES: u64 = 1 << 30;

/// Bytes of shown text that cost one operation (decision #211). A string is one operand however
/// long, and the engine holds about 32 bytes beside each code it shows while the page is read, an
/// operation about 620. So a page's text costs one operation for every 16 bytes of it, counted
/// together: the bytes its strings hold, what they decode to past that, the font name each run they
/// make carries, and a byte for each space a `TJ` writes between them. A string set a glyph a run
/// (decision #102) costs one operation more for each of its bytes, as many as the runs it can make,
/// each a run as a `Tj` is. Charged as the text is shown, before a code is split from it, to what
/// is left of the page's allowance, forms' runs included. A page its text takes past
/// [`MAX_PAGE_OPERATIONS`] is refused under it.
pub(crate) const SHOWN_BYTES_PER_OPERATION: usize = 16;

/// Times a run drawn in rendering mode 7, whose clip still stands, is read and left standing that
/// cost one operation (decision #213). A page's paint and the text it shows are compared with each
/// such run whose glyphs lie where they do, to find the runs whose clip they are drawn through, and
/// a run they miss stays to be compared again, so runs crowded where many paints miss them were
/// read once for each: 60,000 of them under 20,000 paints took a minute from 2.4 KB. Each time one
/// is read and left costs about 48 ns, an operation about 270, so a page pays for them as for its
/// operations, counted together, as they are read; a page they take past
/// [`MAX_PAGE_OPERATIONS`] is refused under it.
pub(crate) const CLIP_PASSES_PER_OPERATION: usize = 8;

/// The text a document's pages keep until its artifact is built may be [`FREE_KEPT_TEXT`] and this
/// for each byte of the file (decision #211): each run counts one, and [`KEPT_BYTES_PER_RUN`] of
/// the codes, text and font name it carries one more. Since decision #213 each image placement,
/// annotation and form field counts as a run does, each time a page places or names it, and the
/// text and names an annotation or field carries, and the ids of the runs a placement holds, as a
/// run's bytes do. Pages that share a stream or a form keep text
/// a file's size does not bound; of 6,222 real files the most any keeps is 0.99 for each byte.
///
/// **What the pages keep follows the file's size, not a fixed figure**: extraction takes about 1.4
/// to 2 KB for each run counted, so what a file's pages keep may take about 6 to 7 KB of memory for
/// each of its bytes, 1.3 to 1.6 GB for a 250 KB file, and every byte counts, whether or not
/// anything reads it. A page repeated on pages that share its stream adds about 258 bytes to the
/// file each time, 1,032 runs, so a page keeping more than that is refused past a number of copies:
/// 13 of a dense table keeping 49,437.
pub(crate) const KEPT_TEXT_PER_FILE_BYTE: u64 = 4;

/// What any document's pages may keep beside that: what a 6.5 KB file's pages keep takes at most
/// about 190 MB.
pub(crate) const FREE_KEPT_TEXT: u64 = 1 << 16;

/// How a refusal for the text a document's pages keep begins, which `tag`'s self-check tells from
/// its other refusals (decision #211; #213 counts annotations, fields and placements too).
pub(crate) const KEPT_TEXT_LIMIT: &str =
    "text runs, image placements, annotations and form fields the document's pages keep";

/// Bytes of a kept run's codes, text and font name that count as one more run.
pub(crate) const KEPT_BYTES_PER_RUN: usize = 64;

/// What a page owes for the text it keeps before it charges the document's budget, so pages read
/// in parallel hold at most this, and one run, beside what the budget allows.
pub(crate) const KEPT_CHUNK: usize = 1 << 12;

/// What a space this reader writes between a `TJ`'s strings carries toward what its page keeps,
/// as [`KEPT_BYTES_PER_RUN`] counts it: the space and its index grow a run already kept, and cost
/// about 130 bytes each to the end of the reading, less than an eighth of a run.
pub(crate) const SYNTHESIZED_SPACE_BYTES: usize = 8;

/// Why a stream's bytes were not decoded.
#[derive(Debug)]
pub(crate) enum NotDecoded {
    /// The stream decodes to more than the limit it was given.
    PastLimit,
    /// Its filters failed, as `lopdf`'s own decoder reports, or would undo a predictor row wider
    /// than [`MAX_PREDICTOR_ROW`].
    Failed,
}

/// `stream`'s bytes as `lopdf`'s `decompressed_content` gives them, refused past `limit`, which
/// callers take from [`MAX_DECODED_BYTES`].
pub(crate) fn decoded(stream: &lopdf::Stream, limit: usize) -> Result<Vec<u8>, NotDecoded> {
    if wide_row(stream) {
        return Err(NotDecoded::Failed);
    }
    stream
        .decompressed_content_with_limit(limit)
        .map_err(|e| match e {
            lopdf::Error::Decompress(lopdf::DecompressError::MemoryLimitExceeded { .. }) => {
                NotDecoded::PastLimit
            }
            _ => NotDecoded::Failed,
        })
}

/// Whether decoding `stream` undoes a predictor row above [`MAX_PREDICTOR_ROW`], by `lopdf`'s
/// reading of `/DecodeParms` (`object.rs`, `decompress_predictor`).
pub(crate) fn wide_row(stream: &lopdf::Stream) -> bool {
    predictor_row(stream) > MAX_PREDICTOR_ROW
}

/// The bytes of one row a PNG predictor of `stream` undoes, or 0 where none does.
pub(crate) fn predictor_row(stream: &lopdf::Stream) -> usize {
    let Ok(parms) = stream.dict.get(b"DecodeParms").and_then(Object::as_dict) else {
        return 0;
    };
    let int = |key: &[u8]| parms.get(key).and_then(Object::as_i64).unwrap_or(1);
    // As `lopdf` reckons it: bytes to a pixel, rounded down, times the columns.
    let pixel = int(b"Colors")
        .max(1)
        .saturating_mul(int(b"BitsPerComponent").max(8))
        / 8;
    let row = pixel.saturating_mul(int(b"Columns").max(1));
    let undone = |filter: &&[u8]| matches!(*filter, b"FlateDecode" | b"LZWDecode");
    let undone = (10..=15).contains(&int(b"Predictor"))
        && stream
            .filters()
            .is_ok_and(|filters| filters.iter().any(undone));
    usize::try_from(row).unwrap_or(usize::MAX) * usize::from(undone)
}

/// The refusal for a stream that decodes to more than [`MAX_DECODED_BYTES`].
pub(crate) fn stream_past_ceiling(what: String) -> EngineError {
    EngineError::ResourceLimit {
        limit: format!("decoded bytes of {what}"),
        configured: MAX_DECODED_BYTES.to_string(),
    }
}

/// The refusal for a page whose content, its forms' runs, the text it shows and the mode-7 runs it
/// reads and leaves included, costs more than [`MAX_PAGE_OPERATIONS`] ([`content_cost`],
/// [`SHOWN_BYTES_PER_OPERATION`], [`CLIP_PASSES_PER_OPERATION`]).
pub(crate) fn page_operations_past_ceiling(page_number: u32) -> EngineError {
    content_past_ceiling(format!("page {page_number}"))
}

/// [`page_operations_past_ceiling`] for `what`.
pub(crate) fn content_past_ceiling(what: String) -> EngineError {
    EngineError::ResourceLimit {
        limit: format!(
            "content operations on {what}, or operand tokens / {OPERAND_TOKENS_PER_OPERATION}, \
             or shown text bytes / {SHOWN_BYTES_PER_OPERATION}, \
             or mode-7 runs read and left / {CLIP_PASSES_PER_OPERATION}"
        ),
        configured: MAX_PAGE_OPERATIONS.to_string(),
    }
}

/// What one reading of a document's pages has decoded and tokenised, every page together.
///
/// **One per reading, not one per document**: a library caller extracting twice from one
/// `Document` reads it twice, and is not charged for the first reading on the second.
///
/// **Operations and bytes are charged when a page is read whole**, never in part, and a page that
/// starts after the budget is spent stops at once. Pages run in parallel, so which page crossed is
/// timing; that the document crosses is not — a page stops early only once the budget is already
/// spent — so the refusal, [`ContentBudget::refusal`], names the document and never a page.
///
/// **The text pages keep is charged as they show it** ([`ContentBudget::keep`]), and never
/// released, so it only rises as the pages are read.
///
/// **A page left to be read again alone is held apart** ([`ContentBudget::set_aside`]): what it
/// decoded counts toward the byte ceiling at once, on its own tally, so the parallel read stops
/// for it too, and is charged once more only when the page is read whole. A page that may be
/// left holds its forms apart as it reads them, and releases them as it charges them, once read
/// through ([`ContentBudget::release`]).
#[derive(Debug, Default)]
pub(crate) struct ContentBudget {
    operations: AtomicU64,
    bytes: AtomicU64,
    /// The text pages keep ([`ContentBudget::keep`]).
    kept: AtomicU64,
    /// What each page's dropped readings were charged for the text they kept, by page number,
    /// until the reading that replaces them takes it ([`ContentBudget::take_kept`]).
    kept_by_page: Mutex<BTreeMap<u32, usize>>,
    /// The size of the file the pages are read from, which sets what they may keep.
    file_bytes: u64,
    /// The bytes decoded for content left to be read again alone, page or form.
    aside: AtomicU64,
    /// Each content stream whose deflate data reached its end and whose Adler-32 check failed
    /// with bytes already returned, so `lopdf` kept a short buffer (decision #183), and the bytes
    /// it lost: what the data inflates to, less what `lopdf` kept.
    checks_failed: Mutex<BTreeMap<lopdf::ObjectId, usize>>,
}

impl ContentBudget {
    /// A budget for reading the pages of a file of `file_bytes` bytes, which sets what text they may
    /// keep ([`KEPT_TEXT_PER_FILE_BYTE`]). The default budget is one for a file of no bytes.
    pub(crate) fn for_file(file_bytes: usize) -> Self {
        Self {
            file_bytes: u64::try_from(file_bytes).unwrap_or(u64::MAX),
            ..Self::default()
        }
    }

    /// Record content stream `id`, which `lopdf` returned short of a failed check, losing `lost`
    /// bytes (decision #183). Once per stream, however often it is read: a page read again alone,
    /// a form drawn again, a stream shared by pages.
    ///
    /// **On the budget rather than threaded back through four return types**, because this is the
    /// one thing the budget already is: a per-reading tally every content stream of every page and
    /// form XObject can reach, whichever thread reads it. It charges nothing and refuses nothing —
    /// a failed check is declared, never a refusal (`docs/OPEN-WORK.md` §6).
    pub(crate) fn note_check_failed(&self, id: lopdf::ObjectId, lost: usize) {
        self.checks_failed
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(id, lost);
    }

    /// `(streams, bytes lost)` for [`Self::note_check_failed`], read once when the document's
    /// limitations are built.
    pub(crate) fn failed_checks(&self) -> (u64, u64) {
        let failed = self
            .checks_failed
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let wide = |n: usize| u64::try_from(n).unwrap_or(u64::MAX);
        let lost = failed
            .values()
            .fold(0, |sum: u64, &n| sum.saturating_add(wide(n)));
        (wide(failed.len()), lost)
    }

    /// Hold apart `bytes` decoded for content left to be read again alone, and refuse as
    /// [`Self::refusal`] does.
    ///
    /// **Counted, not charged**: the reading that keeps the content charges it, so a document
    /// that reads is charged what it decoded once. Held apart, they count toward the byte
    /// ceiling without waiting for that reading. They never exceed what it charges — it decodes
    /// the same streams, and the forms before them — so a document they stop was going to cross
    /// the ceiling read whole.
    pub(crate) fn set_aside(&self, bytes: usize) -> Result<(), EngineError> {
        self.aside
            .fetch_add(u64::try_from(bytes).unwrap_or(u64::MAX), Ordering::Relaxed);
        self.refusal()
    }

    /// Release `bytes` held apart for forms of a page then read through, which charges them
    /// itself: only what is left to be read again stays held apart.
    pub(crate) fn release(&self, bytes: usize) {
        self.aside
            .fetch_sub(u64::try_from(bytes).unwrap_or(u64::MAX), Ordering::Relaxed);
    }

    /// The bytes held apart so far, for a test to read.
    #[cfg(test)]
    pub(crate) fn set_aside_so_far(&self) -> u64 {
        self.aside.load(Ordering::Relaxed)
    }

    /// The text pages have been charged for keeping, for a test to read.
    #[cfg(test)]
    pub(crate) fn kept_so_far(&self) -> u64 {
        self.kept.load(Ordering::Relaxed)
    }

    /// `(bytes, cost)` charged so far, for a test to read.
    #[cfg(test)]
    pub(crate) fn spent(&self) -> (u64, u64) {
        (
            self.bytes.load(Ordering::Relaxed),
            self.operations.load(Ordering::Relaxed),
        )
    }

    /// Charge one page read whole: its decoded content bytes and what its content cost.
    pub(crate) fn charge(&self, bytes: usize, operations: usize) -> Result<(), EngineError> {
        let wide = |n: usize| u64::try_from(n).unwrap_or(u64::MAX);
        self.bytes.fetch_add(wide(bytes), Ordering::Relaxed);
        self.operations
            .fetch_add(wide(operations), Ordering::Relaxed);
        self.refusal()
    }

    /// Charge `text` a page keeps ([`KEPT_TEXT_PER_FILE_BYTE`]), as it shows it, and refuse as
    /// [`Self::refusal`] does.
    ///
    /// **Charged while the page is read**, not once it is read whole, so one page holds no more
    /// than the document may keep, nor pages in parallel more than [`KEPT_CHUNK`] each beside it,
    /// but for the run each is building.
    /// A page read again alone, its first reading dropped, is charged only past what that reading
    /// was ([`Self::take_kept`]), since it shows the same text first; a page read again for
    /// recognized text holds both readings while the second is read, and is charged for both. A
    /// page that fails alone (decision #197) stays charged what it had settled, at most
    /// [`KEPT_CHUNK`] short of what it showed.
    pub(crate) fn keep(&self, text: usize) -> Result<(), EngineError> {
        let text = u64::try_from(text).unwrap_or(u64::MAX);
        self.kept.fetch_add(text, Ordering::Relaxed);
        self.refusal()
    }

    /// What the readings of page `page` dropped to be read again alone were charged for the text
    /// they kept, the most any was, taken by the reading that replaces them: it is not charged that
    /// again, and a later reading, for recognized text, holds that one beside it and is charged in
    /// full.
    pub(crate) fn take_kept(&self, page: u32) -> usize {
        self.kept_by_page
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&page)
            .unwrap_or(0)
    }

    /// Record that a reading of page `page`, dropped to be read again alone, was charged `text` for
    /// the text it kept.
    pub(crate) fn kept_read(&self, page: u32, text: usize) {
        if text == 0 {
            return;
        }
        let mut by_page = self
            .kept_by_page
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let most = by_page.entry(page).or_insert(0);
        *most = (*most).max(text);
    }

    /// The document's refusal, if its pages passed a ceiling between them: the same whichever
    /// page crossed.
    ///
    /// **The text they keep is named first**: it only rises, so once crossed it stays crossed, and
    /// a file past that ceiling alone names it whatever the thread count. Pages stop early for any
    /// ceiling, so how far the others rise once one is crossed is timing: a file near two of them
    /// may name either, as one near the operation and byte ceilings could before.
    pub(crate) fn refusal(&self) -> Result<(), EngineError> {
        let kept_ceiling = self
            .file_bytes
            .saturating_mul(KEPT_TEXT_PER_FILE_BYTE)
            .saturating_add(FREE_KEPT_TEXT);
        if self.kept.load(Ordering::Relaxed) > kept_ceiling {
            return Err(EngineError::ResourceLimit {
                limit: format!(
                    "{KEPT_TEXT_LIMIT}, {FREE_KEPT_TEXT} and {KEPT_TEXT_PER_FILE_BYTE} for \
                     each byte of the file, {KEPT_BYTES_PER_RUN} bytes of the codes, text, names \
                     and run ids they carry counting as one more"
                ),
                configured: kept_ceiling.to_string(),
            });
        }
        if self.operations.load(Ordering::Relaxed) > MAX_DOCUMENT_OPERATIONS {
            return Err(EngineError::ResourceLimit {
                limit: "content operations in the document's pages".into(),
                configured: MAX_DOCUMENT_OPERATIONS.to_string(),
            });
        }
        if self.bytes.load(Ordering::Relaxed) > MAX_DOCUMENT_CONTENT_BYTES
            || self.aside.load(Ordering::Relaxed) > MAX_DOCUMENT_CONTENT_BYTES
        {
            return Err(EngineError::ResourceLimit {
                limit: "decoded content bytes in the document's pages".into(),
                configured: MAX_DOCUMENT_CONTENT_BYTES.to_string(),
            });
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn limit_of(e: EngineError) -> (String, String) {
        match e {
            EngineError::ResourceLimit { limit, configured } => (limit, configured),
            other => panic!("expected a resource limit, got {other}"),
        }
    }

    /// **Each document ceiling admits a reading exactly at it and refuses the first unit past.**
    ///
    /// The failure this catches: a ceiling never checked, one off by one, the two counts crossed,
    /// or a refusal naming the other limit.
    #[test]
    fn the_content_budget_admits_to_each_ceiling_and_refuses_past_it() {
        let wide = |n: u64| usize::try_from(n).expect("64-bit");

        let operations = ContentBudget::default();
        operations
            .charge(0, wide(MAX_DOCUMENT_OPERATIONS) - 1)
            .expect("under");
        operations.charge(0, 1).expect("exactly at the ceiling");
        assert_eq!(
            limit_of(operations.charge(0, 1).expect_err("one past it")),
            (
                "content operations in the document's pages".to_string(),
                MAX_DOCUMENT_OPERATIONS.to_string()
            )
        );
        assert!(operations.refusal().is_err(), "and it stays spent");

        let bytes = ContentBudget::default();
        bytes
            .charge(wide(MAX_DOCUMENT_CONTENT_BYTES), 0)
            .expect("exactly at the ceiling");
        assert_eq!(
            limit_of(bytes.charge(1, 0).expect_err("one past it")),
            (
                "decoded content bytes in the document's pages".to_string(),
                MAX_DOCUMENT_CONTENT_BYTES.to_string()
            )
        );

        // Held apart, the same ceiling on their own tally, beside bytes charged that it does not add
        // to: what is held apart is charged again when it is read.
        let aside = ContentBudget::default();
        aside
            .charge(wide(MAX_DOCUMENT_CONTENT_BYTES), 0)
            .expect("charged to it");
        aside
            .set_aside(wide(MAX_DOCUMENT_CONTENT_BYTES))
            .expect("and held apart to it");
        assert_eq!(
            limit_of(aside.set_aside(1).expect_err("one past it")),
            (
                "decoded content bytes in the document's pages".to_string(),
                MAX_DOCUMENT_CONTENT_BYTES.to_string()
            )
        );
    }

    /// **What a document's pages keep may be 65,536 and 4 for each byte of its file** (decision
    /// #211), named ahead of the other ceilings, and a page's readings are remembered at the most
    /// any was charged.
    ///
    /// The failure this catches: a ceiling blind to the file's size, one off by one, a refusal
    /// naming another limit where pages in parallel made that one timing, or a page read again
    /// charged again.
    #[test]
    fn the_text_pages_keep_is_bounded_by_the_file_size() {
        let ceiling = FREE_KEPT_TEXT + 1000 * KEPT_TEXT_PER_FILE_BYTE;
        assert_eq!(ceiling, 69_536, "65,536 and 4 for each of 1,000 bytes");
        let wide = |n: u64| usize::try_from(n).expect("64-bit");
        let kept = ContentBudget::for_file(1000);
        kept.keep(wide(ceiling)).expect("exactly at the ceiling");
        let (limit, configured) = limit_of(kept.keep(1).expect_err("one past it"));
        assert!(
            limit.starts_with(
                "text runs, image placements, annotations and form fields the document's pages keep"
            ),
            "{limit}"
        );
        assert_eq!(configured, ceiling.to_string());

        let both = ContentBudget::for_file(1000);
        both.charge(0, wide(MAX_DOCUMENT_OPERATIONS) + 1)
            .expect_err("operations past theirs");
        let (limit, _) = limit_of(both.keep(wide(ceiling) + 1).expect_err("and text past its"));
        assert!(limit.starts_with("text runs"), "named first: {limit}");

        let pages = ContentBudget::for_file(0);
        assert_eq!(pages.take_kept(3), 0, "a page not read");
        pages.kept_read(3, 40);
        pages.kept_read(3, 25);
        pages.kept_read(4, 7);
        assert_eq!(
            (pages.take_kept(3), pages.take_kept(4)),
            (40, 7),
            "the most each reading was"
        );
        assert_eq!(pages.take_kept(3), 0, "taken once");

        let nothing = ContentBudget::for_file(0);
        nothing
            .keep(wide(FREE_KEPT_TEXT))
            .expect("what any file keeps");
        assert!(nothing.keep(1).is_err(), "and no more");
    }

    /// **A stream decodes to at most its limit, and past it is told from a filter that fails.**
    ///
    /// The failure this catches: an unbounded decode, a limit that truncates instead of refusing,
    /// or a size refusal reported as a broken filter, which would name the wrong cause.
    #[test]
    fn a_stream_decodes_within_its_limit_and_is_refused_past_it() {
        use std::io::Write;
        let plain = vec![b' '; 10_000];
        let mut deflated = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
        deflated.write_all(&plain).expect("deflates");
        let mut dict = lopdf::Dictionary::new();
        dict.set("Filter", lopdf::Object::Name(b"FlateDecode".to_vec()));
        let flate = lopdf::Stream::new(dict, deflated.finish().expect("deflates"));

        assert_eq!(decoded(&flate, 10_000).expect("within"), plain);
        assert!(matches!(decoded(&flate, 9_999), Err(NotDecoded::PastLimit)));

        let raw = lopdf::Stream::new(lopdf::Dictionary::new(), plain.clone());
        assert_eq!(decoded(&raw, 10_000).expect("within"), plain);
        assert!(matches!(decoded(&raw, 9_999), Err(NotDecoded::PastLimit)));

        let mut dict = lopdf::Dictionary::new();
        dict.set("Filter", lopdf::Object::Name(b"NoSuchFilter".to_vec()));
        let broken = lopdf::Stream::new(dict, plain);
        assert!(matches!(
            decoded(&broken, MAX_DECODED_BYTES),
            Err(NotDecoded::Failed)
        ));
    }
}
