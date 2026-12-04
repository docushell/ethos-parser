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

//! v2-S9.1: no A14 erasure counter in this crate reaches its total by an operation that can wrap.
//!
//! The per-reader tests beside each reader prove the fold saturates. This one proves the readers
//! still use it. The two are not the same guard: a fold that is correct and a reader that stopped
//! calling it would leave every one of those tests passing, which is exactly how v2-S9's defect
//! survived — the EPUB sites were repaired and the other seven readers kept the plain `+=` that
//! the review had already reproduced as an 85× under-declaration.

use std::path::{Path, PathBuf};

fn src_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src")
}

/// Every counter declared under **A14**, by the name it carries in the source.
///
/// **The list is the guard.** A counter missing from it is a counter nothing watches, and this
/// list shipped four short: `spine_items_not_read`, `text_outside_a_block`, `undecodable_bytes`
/// and `other_kinds` all reach an artifact as a declared erasure and none of them was named here.
/// `other_kinds` was the one that mattered — it was still on a plain `+=` in two files, because
/// v2-S9.1's own search was for names ending `_not_read` and it does not end that way.
/// [`the_counter_list_is_complete`] now derives the list from the source instead of trusting it.
const ERASURE_COUNTERS: [&str; 17] = [
    "regions_not_read",
    "foreign_text_not_read",
    "shapes_not_read",
    "alternatives_not_read",
    // Decision #136: a DOCX's tracked moves, summed over the parts it reads with `declare`, which
    // the derivation found once the sum left `docx.rs`.
    "moves_not_read",
    "destinations_not_read",
    "text_outside_a_cell",
    "text_outside_a_shape",
    "text_outside_a_block",
    "spine_items_not_read",
    "undecodable_bytes",
    "other_kinds",
    // Decision #135. The number cells whose format is not rendered, and the stated tables past the
    // slot ceiling: the counts `office-number-formats-not-rendered` and `office-tables-not-built`
    // name.
    "formats_not_rendered",
    "tables_not_built",
    // And the dates written in an order this build chose, and the covered cells holding text: the
    // counts `office-locale-dates-written-iso` and `office-covered-cells-not-placed` name.
    "dates_written_iso",
    "cells_covered",
    "covered_text",
];

/// Every `.rs` file in `ethos-parser-office/src`, read from the directory.
///
/// It was a nine-name array — `lib.rs`, the seven readers and `epub.rs` — which is a list exactly
/// as complete as whoever last edited it remembered to be, and this file's whole argument is that
/// such a list is what let v2-S9's defect survive. Three files were outside it (`opc.rs`,
/// `xml.rs`, `zip.rs`); none declares a counter today, and nothing would have noticed if one
/// began to. The directory is the list now, for the same reason
/// `the_fuzz_target_and_seed_corpus_are_present` reads `fuzz/fuzz_targets/` rather than naming
/// its three targets.
fn readers() -> Vec<String> {
    let mut out: Vec<String> = std::fs::read_dir(src_dir())
        .expect("ethos-parser-office/src is readable")
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".rs"))
        .collect();
    out.sort();
    assert!(
        out.len() >= 12,
        "found {} source file(s) in ethos-parser-office/src: {out:?}. Twelve is the number at \
         v2-S13.1; a scan that finds nothing declares nothing and passes.",
        out.len()
    );
    out
}

/// `ethos-parser-pdf`'s document-level accumulators live in one file, and v2-S9.1 repaired two of them.
///
/// They were guarded by nothing: this file scans `ethos-parser-office/src`, and `extract.rs`'s own test
/// exercises the two private helpers rather than the accumulation sites. A path is enough here —
/// the counters are the same shape and the same rule applies to them.
const PDF_EXTRACT: &str = "../../ethos-parser-pdf/src/extract.rs";

/// The `ethos-parser-pdf` counters, which do not share `ethos-parser-office`'s naming.
const PDF_COUNTERS: [&str; 28] = [
    "unclaimed_tree_items",
    "mcids_unbound",
    "composite_fonts",
    "inline_images",
    "unresolved_xobjects",
    "encoding_dropped_runs",
    "props_by_name",
    "unresolved_field_parents",
    // Decision #162: check box and radio button widgets that do not state whether they are on.
    "field_states_not_determinable",
    // v2.2-S2. The `Do` arm that returned `None` and counted nothing. It arrived here because
    // `the_counter_list_is_complete` derived it and this list did not have it — which is the
    // whole reason that derivation exists, and the first time it has caught a real addition.
    "undescended_xobjects",
    // Auto-tagging S1 (`e9acf75`). The runs bound to this engine's own written tree, the count
    // `structure-tree-engine-written` names. Caught the same way, by the first full gate after it
    // landed.
    "computed_bound",
    // Decision #29, S1 (`b06b2fc`). The lines read as headings from their type, the count
    // `headings-inferred-from-type` names. Caught the same way again: its targeted runs did not
    // include this file, and the first run that did found it.
    "fired",
    // Decision #38 (`type-size-v3`). Of those, the lines read from a bold face standing apart,
    // the second count `headings-inferred-from-type` names.
    "bold_headings",
    // Decision #47 (`type-size-v5`). Of those, the labels: bold lines at the head of their text,
    // the third count `headings-inferred-from-type` names.
    "labels",
    // Decision #77 (`type-size-v7`). The lines read as headings whose unit runs past thirty words,
    // read as text instead, the fourth count `headings-inferred-from-type` names.
    "as_text",
    // The right-to-left declaration (2026-09-23, `OPEN-WORK.md` §4). The runs holding a scalar
    // from a right-to-left block, the count `right-to-left-not-reordered` names. Caught the same
    // way a fourth time — the author had read `readers()` and concluded this file scanned only
    // `ethos-parser-office/src`, missing the PDF half forty lines below it.
    "rtl_runs",
    // Review 2026-09-26. The runs holding a `U+FFFD` a font maps a code to, the count
    // `replacement-character-in-text` names.
    "replacement_runs",
    // Decision #192. The runs holding a control character that is not white space, and those
    // holding a private-use one: the counts `control-character-in-text` and
    // `private-use-character-in-text` name.
    "control_runs",
    "private_use_runs",
    // Decision #193. A page's images and unresolved `Do`s, set once where the OCR trigger takes
    // it: the `lost` `scanned-page-not-recognized` states.
    "trigger_images",
    // Review 2026-09-26. The marked-content sequences carrying `/ActualText`, `/Alt` or `/E`,
    // one half of the count `actual-text-not-read` names; the structure walk counts the other.
    "alternate_texts",
    // Review 2026-09-26. The runs whose string ends part-way through a code, the count
    // `string-ends-mid-code` names.
    "partial_code_runs",
    // Review 2026-09-26. The field values and annotation `/Contents` that will not decode, the
    // count `form-annotation-text-undecodable` names.
    "undecodable_object_texts",
    // Decision #37 (`docs/30-FORM-XOBJECTS-SCOPE.md`). The `/MCID`s forms open, the count
    // `form-xobject-mcids-not-bound` names, and the runs drawn through a form, which the tag writer
    // refuses on. Caught the same way, by the targeted run that included this file.
    "form_mcids",
    "form_runs",
    // Decision #43 (`docs/33-UNMAPPED-CODES-SCOPE.md`). The runs read through what the font itself
    // states, the count `unmapped-codes-read-from-font` names. Caught the same way, by the targeted
    // run that included this file.
    "font_read_runs",
    // Decision #120 (`docs/35-OCR-SCOPE.md`). The recognized words whose centre falls outside
    // their page's visible box, the count `recognized-words-outside-visible-box` names. Caught the
    // same way, by the first full gate after it landed.
    "recognized_outside",
    // Decision #161 (`docs/35-OCR-SCOPE.md` §15). The recognized words a drawn run's box covers on
    // a scan carrying a few drawn words, the count `recognized-words-under-drawn-text` names.
    "recognized_under_text",
];

/// An accumulation that cannot wrap: the crate's saturating fold, or `saturating_add` itself.
const SATURATING: [&str; 2] = ["declare(", "saturating_add("];

/// Where each file's shipping half ends.
///
/// The skip is **asserted sound rather than assumed**, and that is not pedantry. This shape is
/// wrong wherever a file's first `#[cfg(test)]` is not its last: `crates/ethos-parser-pdf/src/lib.rs`
/// carries one well above its `pub use` block, so a scan that trimmed there would read that
/// crate's module header and call the rest clean. For these nine the shape holds — one
/// `#[cfg(test)]`, at the end, introducing nothing but `mod tests` — and
/// [`the_test_region_skip_is_sound`] fails the moment that stops being true.
fn shipping_half(source: &str) -> &str {
    source
        .split_once("#[cfg(test)]")
        .map_or(source, |(before, _)| before)
}

/// Normalise every run of whitespace to one space.
///
/// Without this the guard knows exactly one spelling of `x += 1`, and `x  += 1` or a tab walks
/// straight past it.
fn normalise(line: &str) -> String {
    line.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[test]
fn the_test_region_skip_is_sound() {
    for file in readers() {
        let source = std::fs::read_to_string(src_dir().join(&file)).expect("readable source");
        let after = match source.split_once("#[cfg(test)]") {
            Some((_, after)) => after,
            None => continue,
        };
        assert_eq!(
            after.matches("#[cfg(test)]").count(),
            0,
            "{file} has more than one `#[cfg(test)]`, so skipping from the first one hides \
             shipping code between them"
        );
        for line in after.lines() {
            let starts_item = [
                "pub fn ",
                "pub(crate) fn ",
                "fn ",
                "pub struct ",
                "struct ",
                "pub enum ",
                "enum ",
                "pub const ",
                "const ",
                "impl ",
                "pub use ",
                "pub mod ",
                "mod ",
            ]
            .iter()
            .any(|k| line.starts_with(k));
            if starts_item {
                assert!(
                    line.starts_with("mod tests"),
                    "{file} declares `{}` after its first `#[cfg(test)]`. The skip in \
                     `shipping_half` would hide it.",
                    line.trim()
                );
            }
        }
    }
}

/// **The list above is derived, not trusted.**
///
/// Every erasure counter in this crate is a `let mut x = 0u32;` local that ends up on a returned
/// struct. Deriving the set from the source and comparing it to [`ERASURE_COUNTERS`] is what turns
/// the list from a thing someone remembered to update into a thing that cannot silently ship
/// short — which it did: `other_kinds` was missing, and it was missing *and* still on a plain
/// `+=`, in two files.
#[test]
fn the_counter_list_is_complete() {
    let mut derived: Vec<String> = Vec::new();
    for file in readers() {
        let source = std::fs::read_to_string(src_dir().join(&file)).expect("readable source");
        for line in source.lines() {
            let line = normalise(line);
            let Some(rest) = line.strip_prefix("let mut ") else {
                continue;
            };
            let Some((name, tail)) = rest.split_once(" = ") else {
                continue;
            };
            if tail.starts_with("0u32") && !derived.iter().any(|d| d == name) {
                derived.push(name.to_string());
            }
        }
    }
    derived.sort();
    let mut listed: Vec<String> = ERASURE_COUNTERS.iter().map(|c| c.to_string()).collect();
    listed.sort();
    assert_eq!(
        derived, listed,
        "the counters this crate actually declares and the ones this file watches have diverged. \
         A counter missing from ERASURE_COUNTERS is a counter nothing guards."
    );

    // **And the same for the PDF half, which had no completeness check at all.** `PDF_COUNTERS`
    // was a hand-list of eight against `ethos-parser-pdf/src/extract.rs`, derived by nobody, and the
    // argument above — that a list is exactly as complete as whoever last edited it remembered
    // to be — applies to it word for word. The two crates spell a counter differently
    // (`let mut n = 0u32` in the office readers, `let mut n: u32 = 0` in the PDF extractor), so
    // the derivation reads both forms rather than assuming one house style.
    let pdf_source = std::fs::read_to_string(src_dir().join(PDF_EXTRACT)).expect("readable source");
    let mut pdf_derived: Vec<String> = Vec::new();
    for line in pdf_source.lines() {
        let line = normalise(line);
        let Some(rest) = line.strip_prefix("let mut ") else {
            continue;
        };
        let Some((name, tail)) = rest.split_once(" = ") else {
            continue;
        };
        let (name, tail) = match name.split_once(": u32") {
            Some((n, _)) => (n, "0"),
            None => (name, tail),
        };
        if (tail.starts_with("0u32") || tail == "0") && !pdf_derived.iter().any(|d| d == name) {
            pdf_derived.push(name.to_string());
        }
    }
    pdf_derived.sort();
    let mut pdf_listed: Vec<String> = PDF_COUNTERS.iter().map(|c| c.to_string()).collect();
    pdf_listed.sort();
    assert_eq!(
        pdf_derived, pdf_listed,
        "the document-level accumulators `ethos-parser-pdf/src/extract.rs` declares and the ones \
         `PDF_COUNTERS` watches have diverged. This file scans that crate because its own tests \
         do not, so a counter missing here is a counter nothing guards at all."
    );
}

#[test]
fn no_erasure_counter_reaches_its_total_by_an_operation_that_can_wrap() {
    let mut accumulations = 0usize;
    let files = readers();
    let office = files.iter().map(|f| (f.as_str(), &ERASURE_COUNTERS[..]));
    let pdf = std::iter::once((PDF_EXTRACT, &PDF_COUNTERS[..]));
    for (file, counters) in office.chain(pdf) {
        let path = src_dir().join(file);
        let source = std::fs::read_to_string(&path).expect("readable source");
        for (number, raw) in source.lines().enumerate() {
            let line = normalise(raw);
            // A doc comment naming the defect is the reason the repair is here, not the defect.
            if line.starts_with("//") {
                continue;
            }
            // A `let` binds a counter's starting value; it does not accumulate into it.
            if line.starts_with("let ") || line.contains(" let ") {
                continue;
            }
            for counter in counters {
                // Both spellings of "this line adds into the counter". `x = x + 1` wraps exactly
                // as `x += 1` does, and a guard that only knew the second would have called the
                // first clean.
                if !line.contains(&format!("{counter} +="))
                    && !line.contains(&format!("{counter} = "))
                {
                    continue;
                }
                accumulations += 1;
                assert!(
                    SATURATING.iter().any(|s| line.contains(s)),
                    "{file}:{} accumulates `{counter}` by an operation that can wrap past \
                     `u32::MAX` and come back small — the defect v2-S9 reproduced at 85x. Fold it \
                     through `crate::declare` instead.\n  {}",
                    number + 1,
                    line
                );
                break;
            }
        }
    }
    // A guard that scanned nothing passes every assertion above. This is the floor the nine
    // readers actually reach today; it moves only when a counter is added or removed.
    assert!(
        accumulations >= 30,
        "only {accumulations} accumulation(s) found — the guard is reading the wrong files"
    );
}

/// An `as u32` cast is the worse half of the same defect: it wraps in **debug as well as
/// release**, so no test and no CI job can catch it, where a `+=` at least panics in a debug
/// build. Every count that feeds an erasure counter goes through `crate::declared_len`.
///
/// Scanned over the shipping half only. The `#[cfg(test)]` ZIP builders in `ods.rs` and `epub.rs`
/// write genuine 32-bit ZIP header fields, where `as u32` is the format's own width and not a
/// narrowing of anything counted.
#[test]
fn no_erasure_counter_is_narrowed_by_an_unchecked_cast() {
    let mut scanned = 0usize;
    for file in readers() {
        let path = src_dir().join(&file);
        let source = std::fs::read_to_string(&path).expect("readable source");
        for (number, raw) in shipping_half(&source).lines().enumerate() {
            let line = normalise(raw);
            if line.starts_with("//") {
                continue;
            }
            scanned += 1;
            for cast in [".count() as u32", ".len() as u32"] {
                assert!(
                    !line.contains(cast),
                    "{file}:{} narrows an input-driven count with `{cast}`, which wraps silently \
                     in every build profile. Use `crate::declared_len` instead.",
                    number + 1
                );
            }
        }
    }
    assert!(scanned > 2000, "only {scanned} shipping line(s) scanned");
}
