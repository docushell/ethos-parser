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
//!
//! The last two come from a later census, of 7,199 files, and the rows on content operations and
//! tokens from one of 7,209 (decision #210), which found a page far denser than the first census's
//! 166,960 operations.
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
/// whatever the host's core count. 51 pages of 1,630 real files are this dense.
pub(crate) const HEAVY_PAGE_OPERATIONS: usize = 1 << 16;

/// A ceiling on what one reading of a document's pages costs ([`content_cost`]), every page
/// together. Pages may share one content stream, so without it a 5 KB file of a thousand pages each
/// drawing one dense stream is read a thousand times.
pub(crate) const MAX_DOCUMENT_OPERATIONS: u64 = 1 << 25;

/// A ceiling on the content bytes one reading of a document's pages decodes, every page together.
pub(crate) const MAX_DOCUMENT_CONTENT_BYTES: u64 = 1 << 30;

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

/// The refusal for a page whose content, its forms' runs included, costs more than
/// [`MAX_PAGE_OPERATIONS`] ([`content_cost`]).
pub(crate) fn page_operations_past_ceiling(page_number: u32) -> EngineError {
    content_past_ceiling(format!("page {page_number}"))
}

/// [`page_operations_past_ceiling`] for `what`.
pub(crate) fn content_past_ceiling(what: String) -> EngineError {
    EngineError::ResourceLimit {
        limit: format!(
            "content operations on {what}, or operand tokens / {OPERAND_TOKENS_PER_OPERATION}"
        ),
        configured: MAX_PAGE_OPERATIONS.to_string(),
    }
}

/// What one reading of a document's pages has decoded and tokenised, every page together.
///
/// **One per reading, not one per document**: a library caller extracting twice from one
/// `Document` reads it twice, and is not charged for the first reading on the second.
///
/// **Charged when a page is read whole**, or for its content that fails
/// ([`crate::extract::content_operations`]), and a page that starts after the budget is spent stops
/// at once. Pages run in parallel, so which page crossed is timing; that the document crosses is
/// not — a page stops early only once the budget is already spent — so the refusal,
/// [`ContentBudget::refusal`], names the document and never a page.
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
    /// The bytes decoded for content left to be read again alone, page or form.
    aside: AtomicU64,
    /// Each content stream whose deflate data reached its end and whose Adler-32 check failed
    /// with bytes already returned, so `lopdf` kept a short buffer (decision #183), and the bytes
    /// it lost: what the data inflates to, less what `lopdf` kept.
    checks_failed: Mutex<BTreeMap<lopdf::ObjectId, usize>>,
}

impl ContentBudget {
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

    /// The document's refusal, if its pages passed a ceiling between them: the same whichever
    /// page crossed.
    pub(crate) fn refusal(&self) -> Result<(), EngineError> {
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
