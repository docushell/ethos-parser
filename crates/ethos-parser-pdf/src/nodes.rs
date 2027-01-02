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

//! Extracted nodes and their locators (`docs/01-CONTRACT.md` §5).

use ethos_parser_core::{DerivationClass, GeometryPresence, NodeId};
use serde::{Deserialize, Serialize};

/// The PDF variant of `NativeLocator`.
///
/// **Required on every run.** The native locator — page plus character origin plus advance — is
/// the primitive two independent PDF stacks agree on to 0.001 pt, while disagreeing on height by
/// 6.174 pt. That asymmetry is why origins are identity and boxes are inspection
/// (`docs/01-CONTRACT.md` §5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PdfLocator {
    /// 1-based page number.
    pub page: u32,
    /// Baseline origin x, in integer centipoints, top-left system.
    pub origin_x: i64,
    /// Baseline origin y, in integer centipoints, top-left system.
    pub origin_y: i64,
    /// Advance width in integer centipoints, or absent when the document carries no widths.
    ///
    /// `None` is **not** "zero". It means some code in the run has no width from any source this
    /// profile reads — `/Widths`, a composite font's `/W` and `/DW`, or the vendored AFM of a
    /// standard-14 face the document names (decision #22) — so the advance is unknown, and unknown
    /// is what it says. The origin is unaffected: it comes from the content stream.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub advance: Option<i64>,
}

/// Where a character came from, when it did not come from the document.
///
/// LiteParse's `trailing_space_generated` is the best honesty field in the four surveyed projects
/// (parity checklist L6): *"whether the trailing source space was synthesized by PDFium rather
/// than represented by a real space glyph."* This generalises it — a reader that inserts a
/// character has authored content, and unflagged authored content is indistinguishable from
/// evidence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SynthesisReason {
    /// A word gap implied by a `TJ` positioning adjustment, with no space glyph in the document.
    TjGap,
}

/// A character this reader inserted, flagged **where it was created**.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SynthesizedChar {
    /// Index into the run's `text`, counted in `char`s.
    pub char_index: u32,
    /// Why it was inserted.
    pub reason: SynthesisReason,
}

/// One position-aware text run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TextRun {
    /// Stable within this representation and this profile.
    pub id: NodeId,
    /// The decoded text.
    pub text: String,
    /// The character codes that produced it, in order.
    ///
    /// **Not 1:1 with `text`.** A ligature is one code and several scalars: the `fi` glyph is
    /// code `0x03` and characters `f` and `i`. [`Self::scalar_code_mismatch`] declares when the two
    /// counts differ rather than reconciling them, because reconciling means dropping one or the
    /// other.
    pub char_codes: Vec<u32>,
    /// True when `text.chars().count() != char_codes.len()` — Unicode scalar values, not UTF-16
    /// code units or bytes.
    ///
    /// Declared, not silently normalised. LiteParse notes the same caveat in a doc comment; this
    /// puts it on the wire where a consumer can act on it.
    ///
    /// **A comparison of two counts, not a mapping.** A character in [`Self::synthesized`] has no
    /// code and sets it too, so `true` does not by itself mean a code decoded to several
    /// characters.
    pub scalar_code_mismatch: bool,
    /// Characters this reader inserted. Empty for a run taken verbatim from the document.
    pub synthesized: Vec<SynthesizedChar>,
    /// Font resource name. A run drawn inside a form XObject is named by the
    /// resource names that reach its font, joined by `/`: `Xf1/F1` is font `/F1` of the form the page
    /// names `/Xf1` (`docs/30-FORM-XOBJECTS-SCOPE.md`).
    pub font_id: String,
    /// Font size in integer centipoints.
    ///
    /// **Never used as a box height.** It is here because it is a real property of the run;
    /// pdf-inspector's defect was making `height` the same variable (parity checklist P5).
    pub font_size: i64,
    /// The required native locator.
    pub locator: PdfLocator,
    /// Measured ink box, or a typed reason there is none.
    pub geometry: GeometryPresence,
    /// Which region of its page the reading-order cut placed this run in (D4-S2).
    ///
    /// Set after detection and **before** `reorder_page`, which moves whole runs, so the value
    /// travels with its run and needs no index fixing of its own. `None` on a page the cut did
    /// not divide.
    pub region: Option<u32>,
    /// Which block of its page the leading-gap cut placed this run in.
    ///
    /// Set beside [`Self::region`] and travelling the same way. `None` on a page the rule
    /// declined — which, unlike `region`, is common even on a single-column page, because a page
    /// of uniform body text has no gap wide enough to open a second block.
    pub block: Option<u32>,
    /// Which layout unit of its page this run's line joined (decision #38) — as the
    /// representation's `text_run.layout_unit`. Set after headings, which a unit never mixes with
    /// body text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout_unit: Option<u32>,
    /// This run's line was read as a heading from the type the page draws (decision #29).
    ///
    /// Set only on a document that declares no structure, by the rule the profile's
    /// `heading_inference_rule` names — `Computed`, never the author's. Set after the whole
    /// document is read, because the rule's reference is the document's body em. **Absent where
    /// false**, so a run the rule did not touch serializes exactly as it did before the rule
    /// existed.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub inferred_heading: bool,
    /// The inferred heading's level where it is deeper than 1 (decision #38) — as the
    /// representation's `text_run.inferred_heading_level`. Absent at level 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inferred_heading_level: Option<u8>,
    /// The run's font declares itself bold (decision #38), or the run is set a weight class
    /// heavier than its page's body (decision #82) — as the representation's `text_run.bold`.
    /// Absent where false.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub bold: bool,
    /// The run's font declares itself italic — as the representation's `text_run.italic`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub italic: bool,
    /// The weight class of the run's font, as its font states it (decision #64) — what the heading
    /// rule reads beside [`Self::bold`]. Never on the wire.
    #[serde(skip)]
    pub weight: Option<u32>,
    /// The run is set as a superscript or a subscript (decision #40, `crate::scripts`) — as the
    /// representation's `text_run.script`. Absent on a run set on its line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub script: Option<ethos_parser_core::Script>,
    /// A line the page drew strikes the run through (decision #154, `crate::decorations`) — as
    /// the representation's `text_run.strikeout`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub strikeout: bool,
    /// A line the page drew underlines the run (decision #154) — as `text_run.underline`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub underline: bool,
    /// The run's line is page furniture (decision #41, `crate::furniture`) — as the
    /// representation's `text_run.furniture`. Set after layout units, on an undeclared document's
    /// lines; absent elsewhere.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub furniture: Option<ethos_parser_core::Furniture>,
    /// The run as read, where its line is read right to left (decision #54, `crate::bidi`) — as
    /// the representation's `text_run.reading`. Set before reading order is applied, on every run
    /// of such a line; absent elsewhere. [`Self::text`] keeps the order the page drew.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reading: Option<ethos_parser_core::Reading>,
    /// Marked-content id, when the page declares one for this run.
    ///
    /// `None` means the document did not supply one. Never invented — Workbench rule 3.
    ///
    /// **Extracted**: the raw `BDC` operand, kept as the join key it is. [`Self::structural`] is
    /// the *result* of joining it against the document's structure tree, which is a different
    /// derivation and so a different field — a reader can check one against the other.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mcid: Option<i64>,
    /// The structural address this run resolved to (v1-S3).
    ///
    /// Absent when the page marked nothing here. Present as `pdf_tagged` when the document's
    /// structure tree cites this run's `(page, mcid)`, as `pdf_mcid` when the content stream gave
    /// an id no structure element claims, and as `pdf_artifact` when the page marked this as
    /// furniture rather than content.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub structural: Option<ethos_parser_core::StructuralLocator>,
    /// How this run came to exist. `Extracted` for text read from the content stream.
    pub derivation: DerivationClass,
    /// What was observed about this run beyond its text (v1-S6).
    ///
    /// **The run is here either way.** A finding is added to a node, never a reason to drop one:
    /// OpenDataLoader deletes low-contrast text before returning a page, so its caller cannot
    /// tell a clean document from a scrubbed one, and that is the defect checklist O21 names.
    ///
    /// Sorted and deduplicated, so two runs observed the same way cannot differ by the order the
    /// observations happened to be made in.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub findings: Vec<ethos_parser_core::TextFinding>,
    /// The run of the page's own this one was read beside (decisions #157, #164). Carried onto
    /// the record's node as [`ethos_parser_core::TextRunAttributes::read_beside`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub read_beside: Option<ethos_parser_core::NodeId>,
    /// Where a recognizer read this run, on a run of derivation `Recognized` (v3,
    /// `docs/35-OCR-SCOPE.md` §6): the image, and the word's corners in its pixels. Absent on every
    /// run the page drew, which therefore serialize exactly as they did before a recognizer
    /// existed. [`Self::locator`] then states the run's place as a text layer would — computed
    /// from these corners, never drawn — and the representation's `recognized` address carries
    /// both.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recognized: Option<RecognizedSource>,
}

/// The image a recognized run was read from, and the word's corners in its pixels as the
/// recognizer read them: the top-left, top-right, bottom-right and bottom-left of its text, in
/// reading orientation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecognizedSource {
    /// The image XObject; `None` for an image file, whose page is the image, for a composed page
    /// (decision #156), and for a page drawn whole (decision #199).
    pub image: Option<ethos_parser_core::PdfObjectNumber>,
    /// The word's corners in the image's own pixel grid.
    pub pixels: [[i32; 2]; 4],
}

impl TextRun {
    /// The run's text in the order it is read: its reading where its line is read right to left
    /// (decision #54), its text everywhere else. Text assembled from runs in reading order is
    /// assembled from this, so a line read right to left never mixes the two orders.
    pub(crate) fn reading_text(&self) -> &str {
        self.reading.as_ref().map_or(&self.text, |r| &r.text)
    }

    /// Whether the scalar count and code count actually disagree.
    ///
    /// Recomputed rather than trusted, so the stored flag can be checked against the data.
    pub fn compute_scalar_code_mismatch(&self) -> bool {
        self.text.chars().count() != self.char_codes.len()
    }
}

/// Per-page extraction result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PageExtract {
    /// 1-based page number.
    pub index: u32,
    /// Page width in integer centipoints, after rotation.
    pub width: i64,
    /// Page height in integer centipoints, after rotation.
    pub height: i64,
    /// Page rotation as declared: 0, 90, 180 or 270.
    pub rotation: i64,
    /// Degrees clockwise beyond `rotation` in which the page is read (decision #155): 90, 180 or
    /// 270, or 0 where its text reads as declared. Width, height and every box are in that frame. Absent
    /// where 0, as on the representation's page.
    #[serde(default, skip_serializing_if = "is_no_turn")]
    pub turn: i64,
    /// The box a viewer shows, in the page's frame (the declared one, turned by [`Self::turn`]),
    /// where it is narrower than the page (decision #62): the `/CropBox` clipped to the media box.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visible: Option<crate::tables::QuantRect>,
    /// Runs in reading order.
    pub runs: Vec<TextRun>,
    /// Ruled tables detected on this page (v1-S1).
    ///
    /// **Empty means the detector looked and found none** — never "did not look". The capability
    /// says which of those two a reader is seeing, and `ethos.grounding.v1` draws the same
    /// distinction with an absent key versus an empty array.
    ///
    /// **Geometric only.** A table the document tagged but no detector matched is in
    /// [`Self::tagged_tables`] instead, kept apart so `accuracy`'s geometric gate scores the
    /// detectors against the tree without the tagged tables — which come from the tree — scoring it
    /// against itself.
    pub tables: Vec<crate::tables::DetectedTable>,
    /// Tables the document's structure tree declares that no geometric detector matched (v2-S24).
    ///
    /// A separate list from [`Self::tables`] because it is a different kind of statement: these are
    /// `Extracted` from the document's own `/Table` tags and carry no geometry, where a detected
    /// table is `Computed` from ink and carries a measured box. Empty for an untagged document, for
    /// a tagged one whose every table a detector matched, and for a page the tree describes no
    /// table on. Omitted from the wire when empty, so a document with no tagged tables is
    /// byte-identical to one produced before this field existed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tagged_tables: Vec<crate::tables::TaggedTableRecord>,
    /// Figure regions the figure rule found on this page (decision #46,
    /// `docs/34-FIGURE-REGIONS-SCOPE.md`). Omitted from the wire when empty, as
    /// [`Self::tagged_tables`] is; the representation carries them as figure records.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub figures: Vec<crate::figures::DetectedFigure>,
    /// The empty boxes the page draws, each beside the run of its line it is drawn by (decision
    /// #168); the representation carries them on its page record.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub drawn_boxes: Vec<ethos_parser_core::DrawnBox>,
    /// Form fields and annotations this page carries (v1-S4).
    ///
    /// **Empty means the walk looked and found none.** The capabilities say which of those a
    /// reader is seeing, exactly as they do for `tables`.
    ///
    /// Separate from `runs` because these are not runs: their text comes from dictionaries that
    /// no content-stream operator mentions. Merging them into the run list is the one thing this
    /// slice exists to prevent.
    pub objects: Vec<PageObjectRecord>,
    /// Images this page painted with `Do` (v1-S6).
    ///
    /// **Empty means the walk looked and found none**, as for `tables` and `objects`. One entry
    /// per placement, in the order the page painted them — the same XObject drawn five times is
    /// five entries sharing one object number, which is the fact a consumer needs to tell that
    /// from five different pictures.
    ///
    /// Separate from `runs` for the reason `objects` is: an image is not text, it has no
    /// baseline, and nothing about it belongs in a reading order over glyphs.
    pub images: Vec<ImageRecord>,
}

/// One image placement, as extraction records it (v1-S6).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImageRecord {
    /// Stable id, allocated like any other node's.
    pub id: NodeId,
    /// Page, XObject number, and the rectangle this placement painted into.
    pub locator: ethos_parser_core::PdfImageLocator,
    /// What the stream dictionary declares, and the digest of its bytes.
    pub attributes: ethos_parser_core::ImageAttributes,
}

/// One annotation or form field, as extraction records it (v1-S4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PageObjectRecord {
    /// Stable id, allocated like any other node's.
    pub id: NodeId,
    /// The object number it was read from, and the rectangle it declares.
    pub locator: ethos_parser_core::PdfObjectLocator,
    /// Its text: a field's value, or an annotation's `/Contents`. Empty where it carries none.
    pub text: String,
    /// The kind-specific facts, which also decide the node kind.
    pub attributes: ethos_parser_core::NodeAttributes,
    /// A role path, when the structure tree cites this object (v1-S4, decision 7).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub structural: Option<ethos_parser_core::StructuralLocator>,
}

/// The ids of `runs` whose origin the box `(x0, y0, x1, y1)` holds, its edges included, in their
/// order (decision #97): the text drawn inside a figure region or over an image, as the figure
/// rule itself counts the text a box holds.
pub(crate) fn runs_inside(runs: &[TextRun], (x0, y0, x1, y1): (i64, i64, i64, i64)) -> Vec<NodeId> {
    runs.iter()
        .filter(|r| {
            (x0..=x1).contains(&r.locator.origin_x) && (y0..=y1).contains(&r.locator.origin_y)
        })
        .map(|r| r.id.clone())
        .collect()
}

/// [`runs_inside`] for each image a page places, as the indices in `runs` of the runs each holds,
/// ascending (decision #213).
///
/// **Read from an index of the runs' origins once the page has compared [`SCANNED_ORIGINS`] of
/// them one by one**: an image placed 300,000 times away from 60,000 runs compared each run with
/// each placement, 15 s from 6.6 KB. A page of a few images reads them as it did before.
pub(crate) struct Origins<'r> {
    runs: &'r [TextRun],
    /// How many origins were compared one by one so far.
    scanned: usize,
    /// How many may be before the index is built: [`SCANNED_ORIGINS`], and fewer in tests.
    scan: usize,
    index: Option<crate::latest::Latest>,
}

/// How many run origins a page's placements compare one by one before [`Origins`] indexes them.
const SCANNED_ORIGINS: usize = 1 << 22;

impl<'r> Origins<'r> {
    pub(crate) fn new(runs: &'r [TextRun]) -> Self {
        Self {
            runs,
            scanned: 0,
            scan: SCANNED_ORIGINS,
            index: None,
        }
    }

    /// The indices of the runs whose origin the box `(x0, y0, x1, y1)` holds, edges included,
    /// ascending: as [`runs_inside`] reads them.
    pub(crate) fn inside(&mut self, (x0, y0, x1, y1): (i64, i64, i64, i64)) -> Vec<usize> {
        let runs = self.runs;
        if self.index.is_none() && self.scanned < self.scan {
            self.scanned = self.scanned.saturating_add(runs.len());
            return (0..runs.len())
                .filter(|&i| {
                    let o = &runs[i].locator;
                    (x0..=x1).contains(&o.origin_x) && (y0..=y1).contains(&o.origin_y)
                })
                .collect();
        }
        // A quantized coordinate is within 2^53, so as a float it is exact, and `<=` on floats
        // reads as on the integers: `[-x, x, -y, y]` at most `[-x0, x1, -y0, y1]` is the box.
        #[allow(clippy::cast_precision_loss)]
        let f = |v: i64| v as f64;
        let index = self.index.get_or_insert_with(|| {
            let mut index = crate::latest::Latest::default();
            for r in runs {
                let (x, y) = (f(r.locator.origin_x), f(r.locator.origin_y));
                index.push([-x, x, -y, y]);
            }
            index
        });
        let mut found = Vec::new();
        index.any_at_most([-f(x0), f(x1), -f(y0), f(y1)], |i| {
            found.push(i);
            false
        });
        found.sort_unstable();
        found
    }
}

fn is_no_turn(turn: &i64) -> bool {
    *turn == 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use ethos_parser_core::{c14n_bytes, GeometryAbsence, IdAllocator, IdKind, Profile, QRect};

    fn run(text: &str, codes: Vec<u32>) -> TextRun {
        let mut alloc = IdAllocator::new(Profile::default().profile_sha256().unwrap());
        TextRun {
            read_beside: None,
            id: alloc.next(IdKind::Span).unwrap(),
            region: None,
            block: None,
            layout_unit: None,
            inferred_heading: false,
            inferred_heading_level: None,
            bold: false,
            italic: false,
            weight: None,
            script: None,
            strikeout: false,
            underline: false,
            furniture: None,
            reading: None,
            text: text.to_string(),
            char_codes: codes,
            scalar_code_mismatch: false,
            synthesized: Vec::new(),
            font_id: "F1".into(),
            font_size: 2400,
            locator: PdfLocator {
                page: 1,
                origin_x: 7200,
                origin_y: 7200,
                advance: Some(1000),
            },
            geometry: GeometryPresence::Absent(GeometryAbsence::NotReportedByReader),
            mcid: None,
            findings: Vec::new(),
            recognized: None,
            structural: None,
            derivation: DerivationClass::Extracted,
        }
    }

    /// **A box holds the runs whose origin it holds, its edges included** (decision #97): a run
    /// set on any corner of the box is inside it, and one a centipoint past any edge is not.
    #[test]
    fn a_box_holds_the_runs_whose_origin_it_holds_edges_included() {
        let at = |text: &str, x: i64, y: i64| {
            let mut r = run(text, vec![65]);
            r.locator.origin_x = x;
            r.locator.origin_y = y;
            r
        };
        let mut alloc = IdAllocator::new(Profile::default().profile_sha256().unwrap());
        let mut runs = vec![
            at("A", 100, 200),
            at("B", 300, 200),
            at("C", 100, 400),
            at("D", 300, 400),
            at("E", 99, 300),
            at("F", 301, 300),
            at("G", 200, 199),
            at("H", 200, 401),
        ];
        for r in &mut runs {
            r.id = alloc.next(IdKind::Span).unwrap();
        }
        let ids = |names: &str| -> Vec<NodeId> {
            runs.iter()
                .filter(|r| names.contains(r.text.as_str()))
                .map(|r| r.id.clone())
                .collect()
        };
        assert_eq!(runs_inside(&runs, (100, 200, 300, 400)), ids("ABCD"));
    }

    /// **An image's runs read from the index are the ones compared one by one** (decision #213),
    /// in their order: on a grid of runs, each box's edges included and a point past each excluded,
    /// an empty box and an inverted one, whether the index is built at the first box, part-way, or
    /// never. The failure this catches: a bound read with the wrong sign, an edge lost to the float
    /// comparison, or the runs given out of order.
    #[test]
    fn an_images_runs_read_from_the_index_are_the_ones_compared() {
        // More than the 512 the index reads one by one before it builds its trees.
        let runs: Vec<TextRun> = (0..2000)
            .map(|k: i64| {
                let mut r = run("x", vec![120]);
                // Scattered over a 50 by 40 grid, a run's place in `runs` unrelated to its place.
                let cell = (k * 7919) % 2000;
                r.locator.origin_x = (cell % 50) * 40;
                r.locator.origin_y = (cell / 50) * 50 - 1000;
                r
            })
            .collect();
        let boxes = [
            (320, -700, 880, 200),
            (321, -699, 879, 199),
            (0, -1000, 1960, 950),
            (1960, 950, 1960, 950),
            (500, 0, 400, 100),
            (-50, -1500, -1, 2000),
            (i64::MIN / 2, i64::MIN / 2, 0, -1000),
        ];
        for scan in [0, 4000, usize::MAX] {
            let mut origins = Origins::new(&runs);
            origins.scan = scan;
            for &b in &boxes {
                let by_one: Vec<usize> = (0..runs.len())
                    .filter(|&i| {
                        let o = &runs[i].locator;
                        (b.0..=b.2).contains(&o.origin_x) && (b.1..=b.3).contains(&o.origin_y)
                    })
                    .collect();
                assert_eq!(origins.inside(b), by_one, "{scan} {b:?}");
            }
            assert_eq!(origins.index.is_some(), scan < usize::MAX, "{scan}");
            assert_eq!(origins.inside(boxes[0]).len(), 15 * 19, "{scan}");
        }
    }

    #[test]
    fn a_ligature_run_reports_a_mismatch() {
        // "fi" is one code and two characters.
        let r = run("fi", vec![0x03]);
        assert!(
            r.compute_scalar_code_mismatch(),
            "two scalars from one code must be declared, not reconciled"
        );
    }

    #[test]
    fn a_plain_run_reports_no_mismatch() {
        let r = run("abc", vec![0x61, 0x62, 0x63]);
        assert!(!r.compute_scalar_code_mismatch());
    }

    #[test]
    fn an_absent_advance_is_omitted_rather_than_zero() {
        let mut r = run("a", vec![0x61]);
        r.locator.advance = None;
        let v = serde_json::to_value(&r.locator).unwrap();
        let s = String::from_utf8(c14n_bytes(&v).unwrap()).unwrap();
        assert!(
            !s.contains("advance"),
            "an unknown advance is omitted, never serialized as 0: {s}"
        );
        assert!(s.contains("origin_x"), "the origin is still exact: {s}");
    }

    #[test]
    fn a_known_advance_is_present() {
        let r = run("a", vec![0x61]);
        let v = serde_json::to_value(&r.locator).unwrap();
        let s = String::from_utf8(c14n_bytes(&v).unwrap()).unwrap();
        assert!(s.contains("\"advance\":1000"));
    }

    #[test]
    fn synthesized_characters_survive_canonicalization() {
        let mut r = run("a b", vec![0x61, 0x62]);
        r.synthesized.push(SynthesizedChar {
            char_index: 1,
            reason: SynthesisReason::TjGap,
        });
        let v = serde_json::to_value(&r).unwrap();
        let bytes = c14n_bytes(&v).unwrap();
        let s = String::from_utf8(bytes.clone()).unwrap();
        assert!(s.contains("\"char_index\":1"));
        assert!(s.contains("\"reason\":\"tj-gap\""));

        let back: TextRun = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(back, r, "the flag must survive a round trip");
    }

    #[test]
    fn a_run_round_trips_through_c14n() {
        let mut r = run("hello", vec![0x68, 0x65, 0x6c, 0x6c, 0x6f]);
        r.geometry = GeometryPresence::Measured(QRect::new(10, 20, 30, 40).unwrap());
        r.mcid = Some(7);
        let bytes = c14n_bytes(&serde_json::to_value(&r).unwrap()).unwrap();
        let back: TextRun = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(back, r);
    }

    #[test]
    fn an_absent_mcid_is_omitted_never_invented() {
        let r = run("a", vec![0x61]);
        let s = String::from_utf8(c14n_bytes(&serde_json::to_value(&r).unwrap()).unwrap()).unwrap();
        assert!(
            !s.contains("mcid"),
            "absent means absent, not a default id: {s}"
        );
    }

    #[test]
    fn no_float_reaches_the_wire() {
        let r = run("a", vec![0x61]);
        // c14n rejects any non-integer number, so success is the assertion.
        c14n_bytes(&serde_json::to_value(&r).unwrap()).expect("no floats in a run");
    }
}
