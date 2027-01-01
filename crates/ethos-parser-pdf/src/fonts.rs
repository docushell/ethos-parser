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

//! Fonts: decoding, widths, and measured metrics.
//!
//! # Three questions per glyph, three independent answers
//!
//! 1. **What character is it?** `ToUnicode` if the document ships one, otherwise the simple
//!    encoding ([`crate::encoding`]). Refused if neither can answer.
//! 2. **How far does it advance?** `/Widths`, a composite font's `/W` and `/DW`, or the vendored
//!    AFM of a standard-14 face the document names. **Unknown if none answers** — see
//!    [`Font::advance_glyph_space`].
//! 3. **What box does the run occupy?** Its pen advance over the font's ascent and descent, from
//!    the embedded font program, the `FontDescriptor` or a standard-14 AFM — an envelope, not
//!    glyph outlines — else [`ethos_parser_core::GeometryAbsence::NotReportedByReader`].
//!
//! Keeping them separate matters because they fail separately. A font can have perfect widths and
//! no metrics, and conflating the two is how `height = font_size` gets written.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::sync::Arc;

use ethos_parser_core::{
    quantize, EngineError, GeometryAbsence, GeometryPresence, QRect, QUANTUM_PER_POINT,
};

use crate::cmap::ToUnicode;
use crate::encoding::{BaseEncoding, SimpleEncoding};

/// Glyph-space units per em in a simple font. PDF 32000-1 §9.2.4.
const GLYPH_SPACE_UNITS: f64 = 1000.0;

/// How a font's advance widths are known, or why they are not.
#[derive(Debug, Clone, PartialEq)]
pub enum WidthSource {
    /// `/Widths` from the font dictionary, indexed from `/FirstChar`.
    Widths {
        /// First code the array covers.
        first_char: i64,
        /// Widths in glyph space.
        widths: Vec<f64>,
        /// `/FontMatrix` scale for Type 3 fonts; `None` means the 1/1000 default.
        type3_scale_x: Option<f64>,
    },
    /// `/W` and `/DW` from a composite font's DESCENDANT CIDFont, keyed by CID (v2.2-S3).
    ///
    /// **A `Type0` font never carries `/Widths`** — PDF 32000-1 §9.7.4.3 puts a composite font's
    /// widths on the descendant, as `/W` spans with `/DW` as the default. Until v2.2-S3 this
    /// module knew only the simple shape, so every composite font fell through to
    /// [`Self::Absent`] and reported an unknown advance while the document supplied a perfectly
    /// good one. Measured on the 200-document `opendataloader-bench` corpus: **50 of 50
    /// documents and 72 of 72 composite fonts** were declared width-absent, and every one of them
    /// had `/W` or `/DW` in the file. A 100% false-positive rate.
    ///
    /// The neighbouring reader already knew: [`crate::metrics::resolve_font_ink`] opens with
    /// *"Type 0 fonts hold their descriptor on the descendant"* and walks `/DescendantFonts`
    /// correctly for the ink envelope. The rule was in the tree, one file away, and had never
    /// been applied to the second reader that needs it.
    Cid {
        /// `first_cid -> (last_cid, width)`, the spans `/W` names, in glyph space.
        ///
        /// A `BTreeMap` rather than a list because the lookup is per glyph on the innermost
        /// extraction loop: `range(..=cid).next_back()` finds the last span beginning at or
        /// before a CID in log time. Both `/W` forms land here — `c [w1 w2 …]` as one
        /// single-CID span per width, and `c_first c_last w` as one span. Both occur in the
        /// wild: 1 143 and 810 respectively on that corpus, so implementing one would have
        /// silently mis-measured the other.
        spans: BTreeMap<u32, (u32, f64)>,
        /// `/DW`, the width of every CID `/W` does not name.
        ///
        /// **1000 when the document omits it, and that is reading rather than guessing**:
        /// §9.7.4.3 states *"Default value: 1000"*, so an absent `/DW` is a declared value the
        /// same way an absent `/Encoding` on a simple font declares the built-in one. The
        /// distinction matters here because it is the difference between this variant and
        /// [`Self::Absent`]: under `/Identity-H` a composite font's advance is therefore
        /// **never** unknown, which is why nothing falls through to `Absent` for width reasons
        /// once the encoding is `/Identity-H`. `/Identity-V` is `Absent` for its direction
        /// (decision #80).
        default: f64,
    },
    /// Adobe's own metrics for a standard-14 face the document named (decision #22).
    ///
    /// §9.6.2.2 lets a font dictionary name one of the standard 14 with no `/Widths` **because** a
    /// conforming reader is expected to hold these metrics, so they are known and merely absent
    /// from the file. That is the same standing [`Self::Cid`] already gives an omitted `/DW`.
    ///
    /// **Only for a face the document itself names.** `Arial` is not `Helvetica` and reaches
    /// [`Self::Absent`] as before — see [`crate::afm::for_base_font`].
    Standard14 {
        /// The Core-14 face, as matched. Carried so a trace names the face rather than a pointer.
        face: &'static str,
        /// The vendored metrics for it.
        metrics: &'static crate::afm::Core14,
    },
    /// No width information in the document, and none this profile may supply.
    ///
    /// Reached by a font that is not one of the standard 14 — where supplying metrics would be a
    /// *substitution* rather than a reading — and by a standard-14 code this profile's encoding
    /// tables do not cover. The advance is reported as unknown rather than guessed. Origins remain
    /// exact: they come from the content stream, not from the font.
    Absent {
        /// Why, as the `detail` of the document-scoped `font-widths-absent` limitation.
        ///
        /// This said *"for the artifact's `not_decoded` list"* until v2-S13.3. That list was M3's
        /// and M4 absorbed it into `assurance.limitations`; the string still travels, under a
        /// name that still exists.
        reason: String,
    },
}

/// How a glyph's characters are determined.
#[derive(Debug, Clone)]
pub enum Decoder {
    /// The document's own `ToUnicode` CMap. Authoritative, save the `€` decision #170 reads where
    /// the program names the glyph `Euro` ([`Font::euro`]), and shared by every font naming its
    /// stream (review 2026-09-26).
    ToUnicode(Arc<ToUnicode>),
    /// A simple encoding plus `/Differences`.
    Simple(SimpleEncoding),
    /// An encoding this profile does not read, and why. The refusal is raised where a string is
    /// first shown with the font, not where a page lists it: a font a page never
    /// draws with decides nothing about the document.
    Refused(String),
    /// `/Identity-H` or `/Identity-V` with no `/ToUnicode` and no mapping this profile reads for
    /// its collection (decision #78), and why nothing decodes. The code is
    /// the CID and two bytes wide (§9.7.4.2), so a string splits and, under `/Identity-H`, the pen
    /// advances as the document says; only the characters are unknown. A run shown with it is
    /// omitted and counted under `broken-font-encoding`, as a simple font's undecodable run is, and
    /// the document is refused only where nothing else decodes (ParseBench, 2026-10-03).
    Undecodable(String),
    /// A predefined CMap whose codes are their characters' own UCS-2 or UTF-16 values (decision
    /// #196): each code is read as the character it is, with no table. Its CIDs, by which `/W`
    /// is keyed, need Adobe's CMap file, which is not vendored, so the font's widths are absent
    /// (`load_cid_widths`).
    Unicode(UnicodeCmap),
}

/// The predefined CMaps of PDF 32000-1 Table 118 whose codes are Unicode (decision #196).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnicodeCmap {
    /// `Uni*-UCS2-*`: every code two bytes, its character's UCS-2 value.
    Ucs2,
    /// `Uni*-UTF16-*`: two bytes, or four for a surrogate pair, in UTF-16BE.
    Utf16,
}

impl UnicodeCmap {
    /// The form an `/Encoding` name reads its codes in, for the eighteen Table 118 names.
    fn named(name: &[u8]) -> Option<Self> {
        match name {
            b"UniGB-UCS2-H" | b"UniGB-UCS2-V" | b"UniCNS-UCS2-H" | b"UniCNS-UCS2-V"
            | b"UniJIS-UCS2-H" | b"UniJIS-UCS2-V" | b"UniJIS-UCS2-HW-H" | b"UniJIS-UCS2-HW-V"
            | b"UniKS-UCS2-H" | b"UniKS-UCS2-V" => Some(Self::Ucs2),
            b"UniGB-UTF16-H" | b"UniGB-UTF16-V" | b"UniCNS-UTF16-H" | b"UniCNS-UTF16-V"
            | b"UniJIS-UTF16-H" | b"UniJIS-UTF16-V" | b"UniKS-UTF16-H" | b"UniKS-UTF16-V" => {
                Some(Self::Utf16)
            }
            _ => None,
        }
    }
}

/// A string under a `Uni*-UTF16` CMap, split as its codespace divides it (§9.7.6.2): two bytes,
/// or four where a high surrogate is followed by a low one. A lone last byte is read as
/// [`Font::split_codes`] reads one, and counted.
fn utf16_codes(bytes: &[u8]) -> (Vec<u32>, usize) {
    let unit = |i: usize| {
        bytes
            .get(i..i + 2)
            .map(|b| (u32::from(b[0]) << 8) | u32::from(b[1]))
    };
    let mut codes = Vec::with_capacity(bytes.len() / 2 + 1);
    let mut i = 0;
    while i < bytes.len() {
        match (unit(i), unit(i + 2)) {
            (Some(high @ 0xD800..=0xDBFF), Some(low @ 0xDC00..=0xDFFF)) => {
                codes.push((high << 16) | low);
                i += 4;
            }
            (Some(unit), _) => {
                codes.push(unit);
                i += 2;
            }
            (None, _) => {
                codes.push(u32::from(bytes[i]));
                return (codes, 1);
            }
        }
    }
    (codes, 0)
}

/// The character a `Uni*` CMap's code is: its own value, or the scalar a four-byte code's
/// surrogate pair encodes. A surrogate standing alone is no character.
fn unicode_char(code: u32) -> Option<char> {
    let (high, low) = (code >> 16, code & 0xFFFF);
    if high == 0 {
        return char::from_u32(code);
    }
    if !(0xD800..=0xDBFF).contains(&high) || !(0xDC00..=0xDFFF).contains(&low) {
        return None;
    }
    char::from_u32(0x10000 + ((high - 0xD800) << 10) + (low - 0xDC00))
}

/// What kind of font a resource declares itself to be (v1-S6.1).
///
/// **This decides how a string is split into character codes, and nothing else does.** PDF
/// 32000-1 §9.6 gives simple fonts single-byte codes — always, unconditionally, whatever else the
/// font ships. §9.7.5 gives a composite font's code width to the CMap named by its `/Encoding`.
///
/// Through v1-S6 the width came from whichever *decoder* the font happened to get, so a simple
/// font that shipped a `/ToUnicode` with a two-byte codespace had its codes read in pairs. That
/// destroyed text on every real document in the corpus and on none of the fixtures — see
/// `docs/history/09-V1-MILESTONES.md` S6.1. The kind is read from the document's own `/Subtype`, which was
/// already parsed and simply never reached the decision.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FontKind {
    /// `Type1`, `TrueType`, `Type3`, `MMType1` — one byte per code, always.
    Simple,
    /// `Type0` — a composite font, whose `/Encoding` CMap decides the width.
    Composite,
}

impl FontKind {
    /// Classify a `/Subtype` name.
    ///
    /// **Anything unrecognised is [`Self::Simple`]**, including a font dictionary that declares no
    /// `/Subtype` at all. Single-byte is the conservative reading: it is what every simple font
    /// uses, it is what this reader did before `/ToUnicode` support existed, and treating an
    /// unlabelled font as composite would split its codes in pairs — which is the exact failure
    /// this type exists to end. A font that really is composite says so; §9.7.1 requires it.
    fn from_subtype(subtype: &str) -> Self {
        match subtype {
            "Type0" => Self::Composite,
            _ => Self::Simple,
        }
    }
}

/// One font resource, resolved.
#[derive(Debug, Clone)]
pub struct Font {
    /// Resource name, e.g. `F1`.
    pub id: String,
    /// What the document declares this font to be. Decides the code width (v1-S6.1).
    pub kind: FontKind,
    /// How to turn codes into characters.
    pub decoder: Decoder,
    /// How to turn codes into advances.
    pub widths: WidthSource,
    /// Set when this font declares itself symbolic, supplies no `/ToUnicode` and names no base
    /// encoding — so its codes were resolved through `StandardEncoding`, which PDF 32000-1
    /// §9.6.6.2 specifies for a NONSYMBOLIC font. Carries the base font name for the
    /// document-scoped limitation's detail, the same shape `WidthSource::Absent` uses.
    pub builtin_encoding_assumed: Option<String>,
    /// This font's measured ascent and descent, in thousandths of an em — the 1000-unit glyph
    /// space; a Type 3 font keeps them only where its /FontMatrix vertical is that space
    /// (`load_font` step 3c) — or a typed absence.
    ///
    /// Font-level rather than per-glyph: a per-glyph ink box needs the glyph outline, which is
    /// M-later work. This is the font's ascent/descent envelope, not glyph ink, and it is
    /// **measured** — from the embedded program, the descriptor, or a standard-14 AFM
    /// (decision #22) — or absent.
    pub ink: FontInk,
    /// Whether the font declares itself bold, as [`font_style`] reads it.
    pub bold: bool,
    /// Whether the font declares itself italic, as [`font_style`] reads it.
    pub italic: bool,
    /// The weight class the font states, 100 to 900, as [`font_style`] reads it (decision #64), or
    /// `None` where it states none.
    pub weight: Option<u32>,
    /// What the font itself states for codes its decoder leaves unmapped (decision #43): its
    /// declared encoding behind a `/ToUnicode`, its `/Differences` glyph names by rule, and an
    /// embedded TrueType program's own tables — [`crate::font_fallback`]. Consulted only where the
    /// decoder has no answer, so nothing the document declared is overridden.
    pub fallback: Arc<BTreeMap<u32, String>>,
    /// Codes this font's `/ToUnicode` declares `¤` that read `€`, because the glyph each selects
    /// the embedded program names the euro sign (decision #170, [`euro_named`]). Kept beside the
    /// map, never written into it: the map stays the one parse every font naming its stream
    /// shares (review 2026-09-26).
    pub euro: Vec<u32>,
}

/// A font's ascent-to-descent envelope, measured or typed-absent.
///
/// Not glyph ink: every glyph of the font gets the same two numbers.
#[derive(Debug, Clone, PartialEq)]
pub enum FontInk {
    /// Ascent and descent in thousandths of an em — the 1000-unit glyph space; a Type 3 font keeps
    /// one only where its /FontMatrix vertical is that space (`load_font` step 3c) — and where
    /// they came from.
    Measured {
        /// Ascent above the baseline.
        ascent: f64,
        /// Descent below the baseline. Negative.
        descent: f64,
        /// `embedded-font-program`, `font-descriptor`, [`crate::afm::SOURCE_ASCENDER`] or
        /// [`crate::afm::SOURCE_FONT_BBOX`].
        source: &'static str,
    },
    /// No metrics available.
    ///
    /// **Never substituted with the font size.** pdf-inspector's `TextItem.height` is literally
    /// the same variable as `font_size` (parity checklist P5) — a font-size-derived box is closer
    /// to invented than measured, and inventing a coordinate is forbidden.
    Absent(GeometryAbsence),
}

impl Font {
    /// Split a string operand into character codes.
    ///
    /// **The width comes from what the font DECLARES ITSELF TO BE, not from how it happens to be
    /// decoded** (v1-S6.1). A simple font is one byte per code, always — `/ToUnicode` maps codes
    /// to Unicode and has no say in how a string is divided (PDF 32000-1 §9.6).
    ///
    /// Through v1-S6 this read the `/ToUnicode` codespace whenever one existed, so a simple font
    /// shipping `<0000><FFFF>` had its codes fused in pairs: 2 827 font instances across the three
    /// real corpus documents, 8 417 runs dropped from one of them, and zero fixtures affected
    /// because every conformance font is a Type1 with no `/ToUnicode`.
    ///
    /// The composite branch is a **declared interim**. Nothing here parses `/Encoding` CMaps, so a
    /// Type0 font's width still comes from its `/ToUnicode` codespace — right for Identity-H, which
    /// is what real documents overwhelmingly use, and unverified otherwise.
    /// `composite-font-codes-from-tounicode` says so on any artifact where it applies, rather than
    /// leaving it to be discovered the way this defect was.
    ///
    /// The second value counts the bytes at the end that make no whole code — a string of odd
    /// length under a two-byte codespace — which the last code is read from as it stands:
    /// `<004142>` reads as codes `[0x41, 0x42]`, as Ghostscript renders it, where pdf.js reads the
    /// lone byte as a code's first and PDF 32000-1 §9.7.6.3 maps it to `.notdef`. The caller counts
    /// such a run so the artifact can say which reading it holds (review 2026-09-26).
    pub fn split_codes(&self, bytes: &[u8]) -> (Vec<u32>, usize) {
        let width = match self.kind {
            FontKind::Simple => 1,
            FontKind::Composite => match &self.decoder {
                Decoder::Unicode(UnicodeCmap::Utf16) => return utf16_codes(bytes),
                Decoder::ToUnicode(t) => t.code_bytes().max(1),
                Decoder::Simple(_) | Decoder::Refused(_) => 1,
                Decoder::Undecodable(_) | Decoder::Unicode(UnicodeCmap::Ucs2) => 2,
            },
        };
        if width == 1 {
            return (bytes.iter().map(|b| u32::from(*b)).collect(), 0);
        }
        let codes = bytes
            .chunks(width)
            .map(|c| c.iter().fold(0u32, |acc, b| (acc << 8) | u32::from(*b)))
            .collect();
        (codes, bytes.len() % width)
    }

    /// Decode one character code to its characters.
    ///
    /// # Errors
    ///
    /// [`EngineError::Unsupported`] when neither the `ToUnicode` CMap nor the encoding can map
    /// the code. Refused rather than replaced: a substitution character in the evidence is a
    /// character the document does not contain.
    pub fn decode_code(&self, code: u32) -> Result<Cow<'_, str>, EngineError> {
        // Borrowed, not owned: this is the innermost loop of extraction — one call
        // per glyph across every document — and both table decoders can lend from their
        // tables; only a `Uni*` CMap's character is made. The error message is built only on the
        // failure path.
        match &self.decoder {
            Decoder::ToUnicode(_) if self.euro.contains(&code) => Ok(Cow::Borrowed("\u{20AC}")),
            Decoder::ToUnicode(t) => {
                t.get(code)
                    .map(Cow::Borrowed)
                    .ok_or_else(|| EngineError::Unsupported {
                        what: "character code".into(),
                        detail: format!(
                            "font /{} has a ToUnicode CMap with no entry for code {code:#04x}",
                            self.id
                        ),
                    })
            }
            Decoder::Simple(e) => {
                let byte = u8::try_from(code).map_err(|_| EngineError::Malformed {
                    what: "character code".into(),
                    detail: format!("code {code:#x} exceeds one byte in a simple font"),
                })?;
                e.decode(byte).map(Cow::Borrowed)
            }
            Decoder::Unicode(_) => unicode_char(code)
                .map(|c| Cow::Owned(c.to_string()))
                .ok_or_else(|| EngineError::Unsupported {
                    what: "character code".into(),
                    detail: format!(
                        "font /{} reads its codes as Unicode under a predefined `Uni*` CMap, and \
                         code {code:#06x} is a surrogate standing alone, which is no character",
                        self.id
                    ),
                }),
            Decoder::Refused(detail) | Decoder::Undecodable(detail) => {
                Err(encoding_refused(detail))
            }
        }
    }

    /// The refusal this font's encoding carries, if it carries one.
    pub fn refusal(&self) -> Option<EngineError> {
        match &self.decoder {
            Decoder::Refused(detail) => Some(encoding_refused(detail)),
            _ => None,
        }
    }

    /// Advance for one code, in **text space units per unit font size**.
    ///
    /// Multiply by font size to get text-space advance. Returns `None` when the document carries
    /// no width information — see [`WidthSource::Absent`].
    pub fn advance_glyph_space(&self, code: u32) -> Option<f64> {
        match &self.widths {
            WidthSource::Absent { .. } => None,
            // Decision #22. Ask this font's own decoder what the code means and look that up, so
            // one arm covers every encoding the profile already reads — WinAnsi, Standard,
            // `/Differences`, `ToUnicode`. Where the document names no base encoding the AFM's
            // own `C` column IS the answer, and for Symbol and ZapfDingbats it is the only one,
            // because their codes are not StandardEncoding.
            WidthSource::Standard14 { metrics, .. } => {
                if let Decoder::Simple(enc) = &self.decoder {
                    if enc.base() == BaseEncoding::Builtin {
                        if let Some(w) = metrics.advance_for_builtin_code(code) {
                            return Some(w);
                        }
                    }
                    // The document names a glyph and the AFM holds that glyph's width, so this
                    // asks the question directly instead of round-tripping through characters.
                    // It is also the only route that reaches a code above ASCII, where
                    // `StandardEncoding`'s table stops — `21` measured that gap and refused to
                    // close it by hand; `winansi_names` closes it by derivation.
                    if let Some(w) = u8::try_from(code)
                        .ok()
                        .and_then(|b| enc.glyph_name(b))
                        .and_then(|n| metrics.advance_for_glyph(n))
                    {
                        return Some(w);
                    }
                }
                metrics.advance_for_text(&self.decode_code(code).ok()?)
            }
            // v2.2-S3. The CID is the code, because `load_cid_widths` refuses to build this
            // variant under any encoding where that is not true by definition. That refusal is
            // what lets this arm be three lines instead of a CMap parser.
            WidthSource::Cid { spans, default } => {
                let width = spans
                    .range(..=code)
                    .next_back()
                    .filter(|(_, (last, _))| code <= *last)
                    .map_or(*default, |(_, (_, w))| *w);
                Some(width / GLYPH_SPACE_UNITS)
            }
            WidthSource::Widths {
                first_char,
                widths,
                type3_scale_x,
            } => {
                let idx = i64::from(code) - first_char;
                let raw = *widths.get(usize::try_from(idx).ok()?)?;
                Some(match type3_scale_x {
                    // Type 3 widths are in glyph space, mapped to text space by /FontMatrix.
                    Some(sx) => raw * sx,
                    None => raw / GLYPH_SPACE_UNITS,
                })
            }
        }
    }

    /// The measured ink box for a run, in the declared top-left system, from its baseline origin,
    /// the pen's travel `pen` and the glyphs' y axis `up` — both vectors already in that system —
    /// and the rendered em.
    ///
    /// The box is the pen extent along the baseline × the font's ascent-to-descent envelope
    /// across it, on the side `up` points. A shear of the glyph axis does not change it (a fake
    /// italic keeps its box), and a zero perpendicular component takes the negative side.
    ///
    /// **A baseline along neither axis has no box.** Its rectangle is turned, no
    /// `[x0, y0, x1, y1]` equals it, and a bounding box would claim page area the text does not
    /// cover — [`GeometryAbsence::NotAxisAligned`], the refusal a turned image already gets.
    ///
    /// **The tolerance is a corner bound.** A corner at distance `s` across the baseline moves
    /// `|cross| · s / |along|` along the axis, and the far end moves `|cross|` across it, so
    /// `|cross| · max(|along|, h) < ε · |along|` puts every corner of an accepted rectangle within
    /// one centipoint, per coordinate and before rounding, of the turned rectangle's. `|along|`
    /// rather than the travel's full length makes the bound conservative. It is not the
    /// quantized-corner rule `images.rs` uses: that depends on where rounding boundaries fall,
    /// and it would retype an upright run narrower than a quantum from `NotReportedByReader`.
    ///
    /// # Errors
    ///
    /// Never. Absence is a value, not an error: a run without metrics is still evidence, and its
    /// origin is still exact.
    pub fn ink_box(
        &self,
        origin_x_pt: f64,
        origin_y_pt: f64,
        pen: (f64, f64),
        up: (f64, f64),
        em_scale_pt: f64,
    ) -> GeometryPresence {
        let FontInk::Measured {
            ascent, descent, ..
        } = &self.ink
        else {
            let FontInk::Absent(why) = &self.ink else {
                unreachable!("FontInk has two variants")
            };
            return GeometryPresence::Absent(*why);
        };

        // Unreachable from a document: a non-finite advance refuses it before a box is asked for.
        if !pen.0.is_finite() || !pen.1.is_finite() {
            return GeometryPresence::Absent(GeometryAbsence::NotReportedByReader);
        }

        // Ascent/descent are glyph-space units per em; scale by the RENDERED em height.
        //
        // **Not the `Tf` operand.** This used to take `font_size` straight off the text
        // state, which is the operand and not the size anything is drawn at: §9.4.4 composes the
        // rendered glyph from `Tfs`, the text matrix and the CTM. A producer that emits
        // `1 0 0 1 0 0 Tm` with `/F1 10 Tf` and one that emits `10 0 0 10 0 0 Tm` with
        // `/F1 1 Tf` draw identical pages, and this measured the second at a tenth of the first —
        // about a point tall, on every run of every document written that way.
        //
        // The pen's travel never had that bug, and since docs/22 §9 items 1 and 2 it is a vector
        // carried through the text matrix, the CTM and `/Rotate`, so the two axes of one rectangle
        // are in one space whichever way the run is turned.
        let (ascent_pt, descent_pt) = envelope_pt(*ascent, *descent, em_scale_pt);

        let horizontal = pen.0.abs() >= pen.1.abs();
        let (along, cross, up_positive) = if horizontal {
            (pen.0, pen.1, up.1 > 0.0)
        } else {
            (pen.1, pen.0, up.0 > 0.0)
        };

        if along == 0.0 {
            // A run that travels nowhere covers no area, so there is no box — and since v1-S6.2 it
            // says which kind of nothing that is. It was `NotReportedByReader`, which claims the
            // reader failed; the reader did not fail, the run has no extent. Dominance puts
            // `cross` at zero here too.
            return GeometryPresence::Absent(GeometryAbsence::NoInkToMeasure);
        }

        // An envelope that overflowed (a rendered em past f64) is an unquantizable box, as it was
        // through 0.57.0 — and says so before the axis test, which would read its NaN product as a
        // turned baseline and blame the direction of a run that may be upright.
        if !ascent_pt.is_finite() || !descent_pt.is_finite() {
            return GeometryPresence::Absent(GeometryAbsence::NotReportedByReader);
        }

        // Accepted only when the bound is provably under the tolerance: an incomparable (NaN)
        // product refuses the box rather than building one.
        let h = ascent_pt.abs().max(descent_pt.abs());
        let corner_drift = cross.abs() * along.abs().max(h);
        let tolerance = crate::content::COORD_EPSILON * along.abs();
        if corner_drift.partial_cmp(&tolerance) != Some(std::cmp::Ordering::Less) {
            return GeometryPresence::Absent(GeometryAbsence::NotAxisAligned);
        }

        let (x0_pt, y0_pt, x1_pt, y1_pt) = edges(
            origin_x_pt,
            origin_y_pt,
            horizontal,
            along,
            up_positive,
            ascent_pt,
            descent_pt,
        );

        let (Ok(x0), Ok(y0), Ok(x1), Ok(y1)) = (
            quantize(x0_pt, QUANTUM_PER_POINT),
            quantize(y0_pt, QUANTUM_PER_POINT),
            quantize(x1_pt, QUANTUM_PER_POINT),
            quantize(y1_pt, QUANTUM_PER_POINT),
        ) else {
            return GeometryPresence::Absent(GeometryAbsence::NotReportedByReader);
        };

        match QRect::new(x0, y0, x1, y1) {
            Ok(r) => GeometryPresence::Measured(r),
            // A degenerate rectangle is refused rather than nudged into validity.
            Err(_) => GeometryPresence::Absent(GeometryAbsence::NotReportedByReader),
        }
    }
}

/// Ascent and descent, glyph-space units per em, as lengths at the rendered em.
///
/// Its own function so the operation order every upright box was quantized from is under test
/// with [`edges`]: `(a / 1000) × em`, never `a × em / 1000` or `a × (em / 1000)`.
fn envelope_pt(ascent: f64, descent: f64, em_scale_pt: f64) -> (f64, f64) {
    (
        (ascent / GLYPH_SPACE_UNITS) * em_scale_pt,
        (descent / GLYPH_SPACE_UNITS) * em_scale_pt,
    )
}

/// The four unquantized edges `(x0, y0, x1, y1)` of an axis-aligned run box.
///
/// `along` runs from the origin along x when `horizontal`, else along y, and may be negative; the
/// envelope lies on the positive side of the baseline when `up_positive`, else on the negative.
///
/// **Operation order is load-bearing.** On an upright run this is `(ox, oy − ascent_pt,
/// ox + along, oy − descent_pt)` with `ascent_pt` from [`envelope_pt`] — the 0.57.0 expressions
/// exactly, and a regrouping moves last bits that quantization can turn into a centipoint.
/// `upright_edges_are_bitwise_the_legacy_expressions` pins both functions.
fn edges(
    origin_x_pt: f64,
    origin_y_pt: f64,
    horizontal: bool,
    along: f64,
    up_positive: bool,
    ascent_pt: f64,
    descent_pt: f64,
) -> (f64, f64, f64, f64) {
    let (o_along, o_across) = if horizontal {
        (origin_x_pt, origin_y_pt)
    } else {
        (origin_y_pt, origin_x_pt)
    };
    let (a0, a1) = if along > 0.0 {
        (o_along, o_along + along)
    } else {
        (o_along + along, o_along)
    };
    let (c0, c1) = if up_positive {
        (o_across + descent_pt, o_across + ascent_pt)
    } else {
        (o_across - ascent_pt, o_across - descent_pt)
    };
    if horizontal {
        (a0, c0, a1, c1)
    } else {
        (c0, a0, c1, a1)
    }
}

/// Resolve every font in a page's resource dictionary.
///
/// # Errors
///
/// [`EngineError`] if a font dictionary is present but unreadable. A page with no `/Font`
/// resource yields an empty map rather than an error — that is a page without text, not a broken
/// page.
pub fn load_page_fonts(
    doc: &crate::document::Document,
    page_dict: &lopdf::Dictionary,
) -> Result<BTreeMap<String, Arc<Font>>, EngineError> {
    match crate::extract::page_resources(doc.inner(), page_dict) {
        Some(resources) => load_fonts(doc, &resources),
        None => Ok(BTreeMap::new()),
    }
}

/// Resolve every font in one resource dictionary: a page's, or a form XObject's own
/// (`docs/30-FORM-XOBJECTS-SCOPE.md` §4).
///
/// # Errors
///
/// As [`load_page_fonts`].
pub(crate) fn load_fonts(
    doc: &crate::document::Document,
    resources: &lopdf::Dictionary,
) -> Result<BTreeMap<String, Arc<Font>>, EngineError> {
    let mut out = BTreeMap::new();

    let Some(fonts) = resolve_dict(doc.inner(), resources.get(b"Font").ok()) else {
        return Ok(out);
    };

    for (name, value) in fonts.iter() {
        let id = String::from_utf8_lossy(name).to_string();
        // Fonts are shared document-wide via inherited /Resources, and parsing one
        // inflates and reads its /ToUnicode CMap and embedded font program — so the
        // parse is cached on the document, keyed by (object id, resource name).
        // Only referenced fonts can be cached: an inline dictionary has no object
        // id, and gets parsed per page as before.
        let reference = match value {
            lopdf::Object::Reference(oid) => Some(*oid),
            _ => None,
        };
        if let Some(oid) = reference {
            if let Some(cached) = doc.cached_font(oid, &id) {
                out.insert(id, cached);
                continue;
            }
        }
        let Some(fd) = resolve_dict(doc.inner(), Some(value)) else {
            return Err(EngineError::Malformed {
                what: "font resource".into(),
                detail: format!("/{id} does not resolve to a dictionary"),
            });
        };
        let font = Arc::new(load_font(doc.inner(), &id, &fd, doc.tounicode())?);
        if let Some(oid) = reference {
            doc.cache_font(oid, &id, Arc::clone(&font));
        }
        out.insert(id, font);
    }

    Ok(out)
}

/// The refusal of an encoding this profile does not read, as `load_font` found it.
fn encoding_refused(detail: &str) -> EngineError {
    EngineError::Unsupported {
        what: "encoding".into(),
        detail: detail.to_string(),
    }
}

fn load_font(
    doc: &lopdf::Document,
    id: &str,
    fd: &lopdf::Dictionary,
    tounicode: &crate::cmap::ToUnicodeCache,
) -> Result<Font, EngineError> {
    let subtype = fd
        .get(b"Subtype")
        .ok()
        .and_then(|o| o.as_name().ok())
        .map(|n| String::from_utf8_lossy(n).to_string())
        .unwrap_or_else(|| "Unknown".to_string());

    // `/BaseFont` was deliberately not read from M7 until decision #22, on the reasoning that a
    // font name "would only be useful for substituting metrics this profile refuses to
    // substitute". Decision #22 drew the line one step in from there: reading Helvetica's own
    // metrics for a font the document CALLS Helvetica is reading the document, and only
    // supplying them for `Arial` is the substitution that stays refused. So the name now has two
    // readers — the standard-14 lookup below, and `base_font_detail` for limitation details.

    // 1. Decoder — ToUnicode wins when the document ships one, save the `€` read below where the
    //    program names the glyph `Euro` (decision #170). A filter that does not decode
    //    leaves the stream's raw bytes, which by its own declaration are not the CMap: refused,
    //    as a page's content stream is, rather than parsed.
    let decoder = if let Some(stream) = resolve_stream(doc, fd.get(b"ToUnicode").ok()) {
        let bytes = || {
            use crate::budget::{decoded, stream_past_ceiling, NotDecoded, MAX_DECODED_BYTES};
            decoded(&stream, MAX_DECODED_BYTES).map_err(|e| match e {
                NotDecoded::PastLimit => stream_past_ceiling(format!("font /{id}'s /ToUnicode")),
                NotDecoded::Failed => EngineError::Unsupported {
                    what: "ToUnicode stream filter".into(),
                    detail: format!(
                        "/{id}: the /ToUnicode stream's filter did not decode, and its raw bytes \
                         are not the CMap the font declares"
                    ),
                },
            })
        };
        // Parsed once per stream and shared, whatever font names it. A stream is always an
        // indirect object in a parsed document; the direct arm is for one built in memory.
        Decoder::ToUnicode(match fd.get(b"ToUnicode") {
            Ok(lopdf::Object::Reference(oid)) => tounicode.get_or_parse(*oid, bytes)?,
            _ => Arc::new(ToUnicode::parse(&bytes()?)?),
        })
    } else if let Some(lopdf::Object::Dictionary(_)) =
        resolve_object(doc, fd.get(b"ToUnicode").ok())
    {
        // `lopdf` loads a stream whose `/Length` misses its `endstream` as its bare dictionary.
        // Taken for no `/ToUnicode`, the font's codes read as letters the document denies.
        Decoder::Refused(format!(
            "font /{id}'s /ToUnicode did not load as a stream, so what its codes read as is not \
             known"
        ))
    } else if FontKind::from_subtype(&subtype) == FontKind::Composite
        && !matches!(fd.get(b"Encoding"), Ok(lopdf::Object::Name(_)))
    {
        // A composite font's codes are CIDs under the CMap its `/Encoding` names, and an embedded
        // CMap is not parsed here. Read one byte at a time through a simple encoding they are
        // characters the document never stated: refused, as a named CMap with no `/ToUnicode` is,
        // at the first string shown with the font.
        Decoder::Refused(format!(
            "composite font /{id} names no CMap this profile reads as its /Encoding (an \
             embedded CMap is not parsed) and supplies no `/ToUnicode`, so this profile has \
             no source for CID to Unicode"
        ))
    } else {
        // An encoding this profile does not carry is refused where the font is drawn with, as
        // above; any other failure is still the page's.
        match load_simple_encoding(doc, fd) {
            Ok(encoding) => Decoder::Simple(encoding),
            Err(EngineError::Unsupported { what, detail }) if what == "encoding" => {
                let name = match fd.get(b"Encoding") {
                    Ok(lopdf::Object::Name(n)) => n.as_slice(),
                    _ => b"",
                };
                let composite = FontKind::from_subtype(&subtype) == FontKind::Composite;
                if composite && matches!(name, b"Identity-H" | b"Identity-V") {
                    // Decision #78: the code is the CID, and an Adobe collection's CIDs are
                    // stated by Adobe's published mapping for it.
                    match collection_mapping(doc, fd) {
                        Some(map) => Decoder::ToUnicode(map),
                        None => Decoder::Undecodable(detail),
                    }
                } else if let Some(cmap) = UnicodeCmap::named(name).filter(|_| composite) {
                    // Decision #196: under these CMaps the code is the character.
                    Decoder::Unicode(cmap)
                } else {
                    Decoder::Refused(detail)
                }
            }
            Err(e) => return Err(e),
        }
    };

    // 2. Widths.
    let mut widths = load_widths(doc, fd, &subtype, id);

    // 3. Ink metrics. The embedded program they come from is decoded once for every reading of it
    //    below; a composite font's is its descendant's.
    let descendant = resolve_array(doc, fd.get(b"DescendantFonts").ok())
        .and_then(|a| a.first().and_then(|o| resolve_dict(doc, Some(o))));
    let program = embedded_program(doc, descendant.as_ref().unwrap_or(fd));
    let mut ink = crate::metrics::resolve_font_ink(doc, fd, program.as_deref());

    // 3b. Decision #22: a standard-14 face the document named, whose metrics §9.6.2.2 expects a
    //     reader to hold. The two fallbacks are independent because the gaps are — a font can
    //     declare a descriptor and no `/Widths`, or the reverse — and each only ever fills a
    //     typed absence, so nothing the document actually stated is overwritten.
    //
    //     Composite fonts are excluded: their advances are CID-keyed via `/W` and `/DW`, so an
    //     AFM code lookup would be measuring a different thing under the same name. A Type 3
    //     font's envelope, from step 3 or from here, is then subject to 3c.
    if matches!(FontKind::from_subtype(&subtype), FontKind::Simple) {
        if let Some(metrics) = base_font_name(fd)
            .as_deref()
            .and_then(crate::afm::for_base_font)
        {
            if matches!(widths, WidthSource::Absent { .. }) {
                widths = WidthSource::Standard14 {
                    face: metrics.face,
                    metrics,
                };
            }
            if matches!(ink, FontInk::Absent(_)) {
                ink = FontInk::Measured {
                    ascent: metrics.ascent,
                    descent: metrics.descent,
                    source: metrics.vertical_source,
                };
            }
        }
    }

    // 3c. A Type 3 font keeps an envelope only where its glyph space is vertically the default
    //     (`type3_vertical_is_default`), whichever step supplied it: the descriptor, an embedded
    //     program, or 3b's standard-14 face. 3b's width fill is not gated: a Type 3 font must
    //     carry /Widths (PDF 32000-1 Table 112), so that fill reaches only a malformed one.
    if subtype == "Type3" && !type3_vertical_is_default(doc, fd) {
        ink = FontInk::Absent(GeometryAbsence::NotReportedByReader);
    }

    // 4. Did this font get `StandardEncoding` without the specification licensing it? PDF 32000-1
    //    §9.6.6.2 names that fallback for a NONSYMBOLIC font; Table 123 puts Symbolic at bit 3
    //    and Nonsymbolic at bit 6. A font that sets the first, sets no `/ToUnicode` and names no
    //    base is being decoded through a table it never asked for — reported, never dropped.
    let builtin_encoding_assumed = match &decoder {
        Decoder::Simple(enc) if enc.base() == BaseEncoding::Builtin && is_symbolic(doc, fd) => {
            Some(base_font_detail(fd))
        }
        _ => None,
    };

    let (bold, italic, weight) = font_style(doc, fd, program.as_deref());
    // A TrueType font's codes are read by its own program, whatever `/DescendantFonts` it names.
    let program = if subtype == "TrueType" && descendant.is_some() {
        embedded_program(doc, fd)
    } else {
        program
    };
    // Decision #170: a TrueType glyph its own program names `Euro` reads as `€` where the font's
    // `/ToUnicode` declares `¤` ([`euro_named`]).
    let euro = match (&decoder, program.as_deref()) {
        (Decoder::ToUnicode(map), Some(program)) if subtype == "TrueType" => {
            euro_named(doc, fd, map, program)
        }
        _ => Vec::new(),
    };
    let fallback = Arc::new(fallback_map(doc, fd, &subtype, program.as_deref()));
    Ok(Font {
        id: id.to_string(),
        kind: FontKind::from_subtype(&subtype),
        decoder,
        widths,
        builtin_encoding_assumed,
        ink,
        bold,
        italic,
        weight,
        fallback,
        euro,
    })
}

/// What the font itself states for codes (decision #43): a simple font's declared encoding, then
/// its embedded TrueType program — a composite font's only under `/Identity-H` or `/Identity-V`,
/// where the code is the CID, and a simple font's only where the program is TrueType. The encoding
/// answers first where both do. `program` is the font's or its descendant's, decoded by the caller.
fn fallback_map(
    doc: &lopdf::Document,
    fd: &lopdf::Dictionary,
    subtype: &str,
    program: Option<&[u8]>,
) -> BTreeMap<u32, String> {
    use crate::font_fallback::{from_encoding, from_program, Glyphs};
    let composite = FontKind::from_subtype(subtype) == FontKind::Composite;
    let mut map = if composite {
        BTreeMap::new()
    } else {
        load_simple_encoding(doc, fd)
            .map(|enc| from_encoding(&enc))
            .unwrap_or_default()
    };
    let holder = if composite {
        match resolve_array(doc, fd.get(b"DescendantFonts").ok())
            .and_then(|a| a.first().and_then(|o| resolve_dict(doc, Some(o))))
        {
            Some(d) => d,
            None => return map,
        }
    } else {
        fd.clone()
    };
    let Some(bytes) = program else {
        return map;
    };
    let cid_to_gid = match resolve_object(doc, holder.get(b"CIDToGIDMap").ok()) {
        Some(lopdf::Object::Stream(s)) => {
            match crate::budget::decoded(&s, crate::budget::MAX_DECODED_BYTES) {
                Ok(map) => Some(map),
                // A map stated and not read is not the identity: the program says nothing then.
                Err(_) => return map,
            }
        }
        Some(lopdf::Object::Dictionary(_)) => return map,
        _ => None,
    };
    let glyphs = if composite {
        let identity = matches!(
            fd.get(b"Encoding"),
            Ok(lopdf::Object::Name(n)) if matches!(n.as_slice(), b"Identity-H" | b"Identity-V")
        );
        if !identity {
            return map;
        }
        Glyphs::Cid(cid_to_gid.as_deref())
    } else if subtype == "TrueType" {
        Glyphs::Symbol
    } else {
        return map;
    };
    for (code, text) in from_program(bytes, glyphs) {
        map.entry(code).or_insert(text);
    }
    map
}

/// The program `holder`'s descriptor embeds, decoded: `/FontFile2`, TrueType, else `/FontFile3`,
/// which may hold OpenType. `/FontFile` is Type 1, which `skrifa` does not read.
///
/// A filter that does not decode leaves the raw bytes, which are not the program: there is none
/// then, and the descriptor answers instead, as it does for a program `skrifa` cannot parse — and
/// for one decoding past the ceiling, which no real program does (review 2026-09-25).
pub(crate) fn embedded_program(
    doc: &lopdf::Document,
    holder: &lopdf::Dictionary,
) -> Option<Vec<u8>> {
    let descriptor = resolve_dict(doc, holder.get(b"FontDescriptor").ok())?;
    let program = resolve_stream(doc, descriptor.get(b"FontFile2").ok())
        .or_else(|| resolve_stream(doc, descriptor.get(b"FontFile3").ok()))?;
    crate::budget::decoded(&program, crate::budget::MAX_DECODED_BYTES).ok()
}

/// The codes a simple TrueType font's `/ToUnicode` declares `¤` whose glyph the font's embedded
/// program names the euro sign (decision #170, `declared-font-codes-v5`,
/// [`crate::font_fallback::euro_glyphs`]), which [`Font::decode_code`] reads `€`.
///
/// Mac OS 8.5 put the euro sign at Mac Roman's 0xDB, where PDF 32000-1 Annex D.2 keeps `currency`.
/// A page macOS Quartz wrote declares `¤` for the glyph its subset program's Mac Roman cmap selects
/// and its `post` table names `Euro`, and the page shows `€`. The program's name is the narrower
/// statement, and the only one this reads over a declared map: no other character is replaced, and
/// a code the map declares anything else keeps it.
///
/// Only in the shape PDF 32000-1 §9.6.6.4 reads by the code alone through that cmap, with no
/// `/Encoding` to read by name instead: a symbolic font with no `/Encoding`, whose program has no
/// (3,0) cmap to come first. Any other shape keeps `¤` by choice, not because its glyph is known
/// to differ: §9.6.6.4 reads a symbolic font's code through (1,0) whatever its `/Encoding` says, as
/// Ghostscript does, but MuPDF reads it by name; and a nonsymbolic font is read by name, which
/// reaches a full system font's `currency` glyph through (3,1), and the (1,0) glyph only where the
/// program has no (3,1).
fn euro_named(
    doc: &lopdf::Document,
    fd: &lopdf::Dictionary,
    map: &ToUnicode,
    program: &[u8],
) -> Vec<u32> {
    let currency: Vec<u32> = (0..=255)
        .filter(|&code| map.get(code) == Some("\u{A4}"))
        .collect();
    if currency.is_empty() || fd.has(b"Encoding") || !is_symbolic(doc, fd) {
        return Vec::new();
    }
    crate::font_fallback::euro_glyphs(program, &currency)
}

/// Style words a `/BaseFont` uses for a bold weight, in the case font names write them.
const BOLD_NAMES: [&str; 5] = ["Bold", "Black", "Heavy", "Semibold", "Demibold"];
/// Weight words a `/BaseFont`'s style uses, with the weight class each names (decision #64), the
/// longer before any they hold: `ExtraLight` before `Light`, `SemiBold` before `Bold`. `Medi` and
/// `Regu` are URW's spellings, `Demi` ITC's (decision #93).
const WEIGHT_NAMES: [(&str, u32); 19] = [
    ("thin", 100),
    ("hairline", 100),
    ("extralight", 200),
    ("ultralight", 200),
    ("light", 300),
    ("semibold", 600),
    ("demibold", 600),
    ("demi", 600),
    ("extrabold", 800),
    ("ultrabold", 800),
    ("black", 900),
    ("heavy", 900),
    ("bold", 700),
    ("medium", 500),
    ("medi", 500),
    ("regular", 400),
    ("roman", 400),
    ("book", 400),
    ("regu", 400),
];
/// Style words a `/BaseFont` uses for a slanted face.
const ITALIC_NAMES: [&str; 2] = ["Italic", "Oblique"];

/// Whether a font declares itself bold and italic (`page-observations-v4`), and its weight class
/// (decision #64).
///
/// Read from the font dictionary: the descriptor's `/FontWeight` of 600 or more or its ForceBold
/// flag (PDF 32000-1 Table 123, bit 19) for bold, its Italic flag (bit 7) for italic, and either one
/// where the `/BaseFont` — the composite font's or its descendant's — holds a style word
/// ([`BOLD_NAMES`], [`ITALIC_NAMES`]). **And since `-v4` from the program it embeds**
/// ([`program_style`]): a subset font's dictionary often states no weight its program does.
/// **And since decision #93 from the font's words**: bold where a weight word in its name's style
/// names a class of 600 or more ([`weight_word`]) — `-Demi` — or, where the style names neither
/// weight nor slant ([`slanted`]), the weight a program `skrifa` does not open names: a bare CFF
/// one in its Top DICT ([`cff_weight`]), a Type 1 one in its `FontInfo` ([`type1_weight`]), read as
/// [`stated_class`] reads it. Nothing is estimated from stem widths or glyph outlines. It is a
/// statement about the typeface the document chose, and the projections render it as emphasis; it
/// says nothing about why the author chose it.
///
/// **The weight class** is the descriptor's `/FontWeight`, else the embedded program's `OS/2`
/// weight class, else the class the font's words state — a weight word in the `/BaseFont`'s style,
/// else its program's weight name: what the heading rule reads where a heading is set a weight
/// heavier than its text yet lighter than bold.
///
/// `program` is what the descriptor embeds, decoded ([`embedded_program`]).
fn font_style(
    doc: &lopdf::Document,
    fd: &lopdf::Dictionary,
    program: Option<&[u8]>,
) -> (bool, bool, Option<u32>) {
    // Type 0 fonts hold their descriptor, and their real name, on the descendant.
    let descendant = resolve_array(doc, fd.get(b"DescendantFonts").ok())
        .and_then(|arr| arr.first().and_then(|o| resolve_dict(doc, Some(o))));
    let holder = descendant.as_ref().unwrap_or(fd);
    let descriptor = resolve_dict(doc, holder.get(b"FontDescriptor").ok());
    let number = |key: &[u8]| {
        descriptor
            .as_ref()
            .and_then(|d| d.get(key).ok())
            .and_then(|o| match o {
                lopdf::Object::Integer(i) => Some(*i as f64),
                lopdf::Object::Real(r) => Some(f64::from(*r)),
                _ => None,
            })
    };
    let flags = number(b"Flags").map_or(0, |f| f as i64);
    let names: Vec<String> = [Some(fd), descendant.as_ref()]
        .into_iter()
        .flatten()
        .filter_map(base_font_name)
        .collect();
    let named = |words: &[&str]| names.iter().any(|n| words.iter().any(|w| n.contains(w)));
    let stated = program.and_then(program_style);
    // The class the font's words state (decision #93): a weight word in its name's style, else the
    // weight a program `skrifa` does not open names — but not under a style naming a slant alone,
    // the text weight's, for where the two disagree the program is as often the one wrong:
    // `Degular-Regular`'s and `Degular-Italic`'s name themselves Extra-bold.
    let worded = names.iter().find_map(|n| weight_word(n)).or_else(|| {
        if names.iter().any(|n| slanted(n)) {
            return None;
        }
        program
            .and_then(cff_weight)
            .or_else(|| {
                // One whose filters do not decode states nothing, as for [`embedded_program`].
                use crate::budget::{decoded, MAX_DECODED_BYTES};
                let type1 = resolve_stream(doc, descriptor.as_ref()?.get(b"FontFile").ok())?;
                type1_weight(&decoded(&type1, MAX_DECODED_BYTES).ok()?)
            })
            .and_then(|word| stated_class(&word, &names))
    });
    let bold = flags & (1 << 18) != 0
        || number(b"FontWeight").is_some_and(|w| w >= 600.0)
        || named(&BOLD_NAMES)
        || stated.is_some_and(|(bold, _)| bold)
        || worded.is_some_and(|w| w >= 600);
    let italic =
        flags & (1 << 6) != 0 || named(&ITALIC_NAMES) || stated.is_some_and(|(_, italic)| italic);
    let weight = number(b"FontWeight")
        .filter(|w| (1.0..=1000.0).contains(w))
        .map(|w| w as u32)
        .or_else(|| program.and_then(program_weight))
        .or(worded);
    (bold, italic, weight)
}

/// Whether a `/BaseFont`'s style names a slant (decision #93): `Degular-Italic`, `Face-Oblique`.
fn slanted(name: &str) -> bool {
    name.rsplit_once(['-', ',']).is_some_and(|(_, style)| {
        let style = style.to_ascii_lowercase();
        ITALIC_NAMES
            .iter()
            .any(|word| style.contains(&word.to_ascii_lowercase()))
    })
}

/// The weight a bare CFF program names (decision #93): its Top DICT's `Weight` string (Adobe
/// Technical Note #5176, Table 9), as the program spells it. `None` for bytes that are no CFF —
/// an `sfnt`'s header reads as none — or a Top DICT that names no weight.
fn cff_weight(bytes: &[u8]) -> Option<String> {
    use skrifa::raw::tables::{cff::Cff, postscript::dict};
    use skrifa::raw::{FontData, FontRead};
    let cff = Cff::read(FontData::new(bytes)).ok()?;
    let top = cff.top_dicts().get(0).ok()?;
    // Each entry read takes at least one byte; the first that does not parse ends the read.
    let id = dict::entries(top, None)
        .map_while(Result::ok)
        .find_map(|entry| match entry {
            dict::Entry::Weight(id) => Some(id),
            _ => None,
        })?;
    Some(cff.string(id)?.to_string())
}

/// The weight a Type 1 program names (decision #93): its `FontInfo`'s `/Weight (…)` (Adobe Type 1
/// Font Format, §3.2), read in its clear text — what comes before `eexec`.
fn type1_weight(bytes: &[u8]) -> Option<String> {
    let find = |hay: &[u8], needle: &[u8]| hay.windows(needle.len()).position(|w| w == needle);
    let clear = &bytes[..find(bytes, b"eexec").unwrap_or(bytes.len())];
    let after = &clear[find(clear, b"/Weight")? + b"/Weight".len()..];
    let string = after.trim_ascii_start().strip_prefix(b"(")?;
    let end = string.iter().position(|&b| b == b')')?;
    Some(String::from_utf8_lossy(&string[..end]).into_owned())
}

/// The weight class a program's weight name states (decision #93): the first of [`WEIGHT_NAMES`]
/// its letters hold — `Extra Bold` and `Semi-bold` read as `ExtraBold` and `SemiBold`.
///
/// **Medium states a class only where the font's name says Medium too** ([`says_medium`]):
/// PostScript's own faces name their book weight Medium — Helvetica, Courier, Computer Modern's
/// `CMR10` — so a program's Medium alone does not tell a text face from one a class heavier.
fn stated_class(word: &str, names: &[String]) -> Option<u32> {
    let word: String = word
        .chars()
        .filter(char::is_ascii_alphabetic)
        .map(|c| c.to_ascii_lowercase())
        .collect();
    let class = WEIGHT_NAMES
        .iter()
        .find(|(name, _)| word.contains(name))
        .map(|&(_, class)| class)?;
    (class != 500 || names.iter().any(|n| says_medium(n))).then_some(class)
}

/// Whether a `/BaseFont`'s style says Medium: holds `med`, or opens `md`, in any case —
/// `Gotham-Medium`, `Futura-Med`, `HelveticaNeueLTStd-Md`, `JPMAMProMed`. The style is what follows
/// the name's last `-` or `,`, or the whole name past its subset tag where it has neither.
fn says_medium(name: &str) -> bool {
    let name = name.split_once('+').map_or(name, |(_, rest)| rest);
    let style = name
        .rsplit_once(['-', ','])
        .map_or(name, |(_, style)| style)
        .to_ascii_lowercase();
    style.contains("med") || style.starts_with("md")
}

/// The weight class a font name's style names (decision #64): the first of [`WEIGHT_NAMES`] the
/// style holds, the style being what follows the name's last `-` or `,` — a subset tag holds
/// neither. `None` where it holds none, or the name has no style part.
fn weight_word(name: &str) -> Option<u32> {
    let (_, style) = name.rsplit_once(['-', ','])?;
    let style = style.to_ascii_lowercase();
    WEIGHT_NAMES
        .iter()
        .find(|(word, _)| style.contains(word))
        .map(|&(_, w)| w)
}

/// The weight class an embedded TrueType or OpenType program states in `OS/2` (decision #64), as
/// `skrifa` reads it; `None` for a program it does not open.
fn program_weight(bytes: &[u8]) -> Option<u32> {
    let font = skrifa::FontRef::new(bytes).ok()?;
    let weight = skrifa::MetadataProvider::attributes(&font).weight.value();
    (1.0..=1000.0).contains(&weight).then_some(weight as u32)
}

/// What an embedded TrueType or OpenType program states about its own style (`page-observations-v4`):
/// bold where `OS/2` gives a weight class of 600 or more — or, with no `OS/2` table, where `head`'s
/// macStyle sets its bold bit — and italic where either sets its italic or oblique bit. Read with
/// `skrifa`, which prefers `OS/2` exactly so. `None` for a program `skrifa` does not open: a bare
/// CFF or Type 1 one, or bytes that are no font.
fn program_style(bytes: &[u8]) -> Option<(bool, bool)> {
    let font = skrifa::FontRef::new(bytes).ok()?;
    let attributes = skrifa::MetadataProvider::attributes(&font);
    Some((
        attributes.weight.value() >= 600.0,
        !matches!(attributes.style, skrifa::attribute::Style::Normal),
    ))
}

/// Whether the font's descriptor sets the Symbolic flag and not the Nonsymbolic one.
///
/// PDF 32000-1 Table 123: bit position 3 (value 4) is Symbolic, bit position 6 (value 32) is
/// Nonsymbolic. A descriptor that sets both is contradicting itself and is read as nonsymbolic,
/// because that is the reading under which this profile's fallback is licensed.
fn is_symbolic(doc: &lopdf::Document, fd: &lopdf::Dictionary) -> bool {
    const SYMBOLIC: i64 = 4;
    const NONSYMBOLIC: i64 = 32;
    let Some(descriptor) = resolve_dict(doc, fd.get(b"FontDescriptor").ok()) else {
        return false;
    };
    let Ok(flags) = descriptor.get(b"Flags").and_then(|o| o.as_i64()) else {
        return false;
    };
    flags & SYMBOLIC != 0 && flags & NONSYMBOLIC == 0
}

/// `BaseFont NAME` for a limitation detail, or a fixed string when the font declares none.
/// `/BaseFont` as the document spells it, with no interpretation.
///
/// Separate from [`base_font_detail`], which builds a human sentence for a limitation's `detail`.
/// This one is read by the standard-14 lookup and must stay the raw name.
fn base_font_name(fd: &lopdf::Dictionary) -> Option<String> {
    match fd.get(b"BaseFont") {
        Ok(lopdf::Object::Name(n)) => Some(String::from_utf8_lossy(n).to_string()),
        _ => None,
    }
}

fn base_font_detail(fd: &lopdf::Dictionary) -> String {
    match fd.get(b"BaseFont") {
        Ok(lopdf::Object::Name(n)) => format!("BaseFont {}", String::from_utf8_lossy(n)),
        _ => "a font declaring no /BaseFont".to_string(),
    }
}

fn load_simple_encoding(
    doc: &lopdf::Document,
    fd: &lopdf::Dictionary,
) -> Result<SimpleEncoding, EngineError> {
    let mut base = BaseEncoding::Builtin;
    let mut differences = BTreeMap::new();

    match fd.get(b"Encoding").ok() {
        Some(lopdf::Object::Name(n)) => {
            base = BaseEncoding::from_name(n).ok_or_else(|| EngineError::Unsupported {
                what: "encoding".into(),
                // v2.2-S8. Two different absences reach here, and saying the wrong one sends a
                // reader after data that would not help. An Identity CMap needs no vendoring at
                // all: §9.7.4.2 makes it the identity, so the code IS the CID. What is missing
                // there is the step AFTER that one.
                detail: if matches!(n.as_slice(), b"Identity-H" | b"Identity-V") {
                    format!(
                        "/Encoding /{} maps character codes to CIDs by the identity (§9.7.4.2), \
                         so nothing about the CMap is missing — the code IS the CID. What is \
                         absent is the step after it: this font supplies no `/ToUnicode`, and \
                         {}. Where the ordering is `Adobe-Identity-0` the CIDs are the subset \
                         font's own and no published table decodes them — only the embedded font \
                         program or a `/ToUnicode` can. A substituted character is a character \
                         the document does not contain, so the run is omitted rather than \
                         decoded approximately.",
                        String::from_utf8_lossy(n),
                        if n.as_slice() == b"Identity-H" {
                            "its descendant's /CIDSystemInfo names no character collection whose \
                             CID-to-Unicode mapping this profile carries — Adobe's for \
                             Adobe-Japan1, -GB1, -CNS1, -Korea1 and -KR are (decision #78)"
                        } else {
                            "the CID-to-Unicode mappings this profile carries — Adobe's for \
                             Adobe-Japan1, -GB1, -CNS1, -Korea1 and -KR (decision #78) — are read \
                             only under /Identity-H, where that decision scoped them: a font \
                             under /Identity-V writes down the page (§9.7.4.3), by metrics this \
                             profile does not read, so its runs carry no advance and no box \
                             (decision #80)"
                        }
                    )
                } else {
                    format!(
                        "/Encoding /{} is not a simple encoding this profile carries. Predefined \
                         CMaps (the Adobe CJK set) are not vendored; text shown with one is \
                         refused rather than decoded approximately.",
                        String::from_utf8_lossy(n)
                    )
                },
            })?;
        }
        Some(obj) => {
            if let Some(ed) = resolve_dict(doc, Some(obj)) {
                if let Ok(lopdf::Object::Name(n)) = ed.get(b"BaseEncoding") {
                    // A base this profile does not carry is refused, as the same name is under
                    // `/Encoding`: read as StandardEncoding, MacExpert's `ff fi fl` is `V W X`.
                    base = BaseEncoding::from_name(n).ok_or_else(|| EngineError::Unsupported {
                        what: "encoding".into(),
                        detail: format!(
                            "/BaseEncoding /{} is not a simple encoding this profile carries",
                            String::from_utf8_lossy(n)
                        ),
                    })?;
                }
                if let Ok(lopdf::Object::Array(items)) = ed.get(b"Differences") {
                    let mut code: i64 = 0;
                    for item in items {
                        match item {
                            lopdf::Object::Integer(i) => code = *i,
                            lopdf::Object::Real(r) => code = *r as i64,
                            lopdf::Object::Name(n) => {
                                if let Ok(c) = u8::try_from(code) {
                                    differences.insert(c, String::from_utf8_lossy(n).to_string());
                                }
                                code += 1;
                            }
                            _ => {
                                return Err(EngineError::Malformed {
                                    what: "/Differences array".into(),
                                    detail: "entries must be integers or names".into(),
                                })
                            }
                        }
                    }
                }
            }
        }
        None => {}
    }

    Ok(SimpleEncoding::new(base, differences))
}

/// One number from a PDF object, integer or real.
fn number(obj: Option<&lopdf::Object>) -> Option<f64> {
    match obj? {
        lopdf::Object::Integer(i) => Some(*i as f64),
        lopdf::Object::Real(r) => Some(f64::from(*r)),
        _ => None,
    }
}

/// Whether a Type 3 font's /FontMatrix carries glyph-space y to text space as the 1000-unit
/// glyph space of every other font does (PDF 32000-1 §9.2.4): b = 0, d = 0.001, f = 0.
///
/// Only there do the two readings of a Type 3 font's vertical metrics agree: thousandths of text
/// space (LibreOffice 7.5-7.6 writes its descriptor so under a 1/UPEM matrix; pdf.js reads
/// `/Ascent` so) and the font's own glyph space (§9.6.5). Elsewhere nothing in the file says
/// which it is, so a box built there would rest on a guess. a, c and e reach only x, where the box
/// is the pen's origin and advance, not the ink (docs/22 §3): a large e can draw a glyph outside
/// its box. A matrix absent or not an array is the default `load_widths` reads the widths at. d is
/// compared at single precision, which is how a PDF real is held; b, d and f take no tolerance.
fn type3_vertical_is_default(doc: &lopdf::Document, fd: &lopdf::Dictionary) -> bool {
    let Some(matrix) = resolve_array(doc, fd.get(b"FontMatrix").ok()) else {
        return true;
    };
    let matrix: Option<Vec<f64>> = matrix.iter().map(|o| number(Some(o))).collect();
    matches!(
        matrix.as_deref(),
        Some(&[_, b, _, d, _, f]) if b == 0.0 && d as f32 == 0.001_f32 && f == 0.0
    )
}

/// A composite font's widths, from its descendant CIDFont (v2.2-S3, PDF 32000-1 §9.7.4.3).
///
/// # Why this refuses every encoding but Identity-H
///
/// `/W` is keyed by **CID**, and `advance_glyph_space` is given a **character code**. The map
/// between them is the CMap named by `/Encoding`, and this profile parses no CMaps — the standing
/// interim [`Font::split_codes`] already declares as `composite-font-codes-from-tounicode`. Under
/// `Identity-H` and `Identity-V` the map is the identity by definition (§9.7.4.2), so the code IS
/// the CID and no CMap is needed. Under anything else the CID is unknown, and a width looked up
/// with the wrong key is worse than no width: it is a plausible number, and this engine's whole
/// posture is that a plausible number is the one failure a consumer cannot detect.
///
/// **`Identity-V` is refused for another reason** (decision #80, `advance-over-font-envelope-v2`).
/// It writes down the page: §9.7.4.3 moves its pen by each glyph's vertical displacement, from
/// `/W2` and `/DW2`, and places the glyph by its position vector. `/W` is the horizontal width, so
/// an advance read from it laid the run's box across the page where its glyphs stack down it.
///
/// The restriction costs nothing measurable. All **78** composite fonts on the 200-document
/// `opendataloader-bench` corpus declare `Identity-H` — which is the claim
/// [`Font::split_codes`]'s comment already made in prose (*"right for Identity-H, which is what
/// real documents overwhelmingly use"*) and that this is the first slice to put a number on.
///
/// Widening this past Identity also widens where word spacing can apply: `Interpreter::show` gives
/// no composite font's code 32 any `Tw`, because Identity codes are two bytes. Revisit that gate in
/// the same change.
fn load_cid_widths(doc: &lopdf::Document, fd: &lopdf::Dictionary, id: &str) -> WidthSource {
    let encoding = fd.get(b"Encoding").ok().and_then(|o| o.as_name().ok());
    if matches!(encoding, Some(b"Identity-V")) {
        return WidthSource::Absent {
            reason: format!(
                "font /{id} (Type0{}) declares /Encoding /Identity-V, which writes down the page: \
                 PDF 32000-1 §9.7.4.3 moves its pen by each glyph's vertical displacement, from \
                 the descendant's /W2 and /DW2, and this profile reads neither. Its /W widths are \
                 horizontal, not how far its pen travels, so the advance is ABSENT and no box is \
                 built, rather than one laid across the page where the glyphs stack down it. The \
                 text is unaffected. The pen does not travel over these glyphs, so a later string \
                 in the same text object, with no new placement, is reported where this run \
                 starts.",
                base_font_suffix(fd),
            ),
        };
    }
    if !matches!(encoding, Some(b"Identity-H")) {
        return WidthSource::Absent {
            reason: format!(
                "font /{id} (Type0{}) declares /Encoding {}, and this profile parses no CMaps, so \
                 the mapping from character code to CID is unknown. `/W` is keyed by CID, so a \
                 width read under this encoding would be a plausible number for the wrong glyph \
                 — the one failure a consumer cannot detect. The advance is therefore reported \
                 as ABSENT rather than guessed. **This is not the standard-14 case and nothing \
                 here is waiting on vendored AFM tables**; that sentence belongs to a simple \
                 font with no /Widths. The text is unaffected. The pen does not travel over \
                 these glyphs, so a later string in the same text object, with no new \
                 placement, is reported where this run starts.",
                base_font_suffix(fd),
                encoding.map_or_else(
                    || "no name this reader could read".to_string(),
                    |n| format!("/{}", String::from_utf8_lossy(n))
                ),
            ),
        };
    }

    let Some(descendant) = resolve_array(doc, fd.get(b"DescendantFonts").ok())
        .and_then(|arr| arr.first().and_then(|o| resolve_dict(doc, Some(o))))
    else {
        return WidthSource::Absent {
            reason: format!(
                "font /{id} (Type0{}) declares an Identity encoding but no /DescendantFonts array \
                 this reader could resolve, so there is no CIDFont to read /W or /DW from. \
                 §9.7.4.1 requires exactly one descendant. The advance is ABSENT rather than \
                 assumed, and the document is malformed rather than this profile limited.",
                base_font_suffix(fd),
            ),
        };
    };

    // §9.7.4.3: `/DW` defaults to 1000 when the document omits it. Reading a normative default is
    // reading the document, not guessing at it — the same standing as an absent `/Encoding` on a
    // simple font meaning the built-in one. So from here the advance is always known.
    let default = number(descendant.get(b"DW").ok()).unwrap_or(1000.0);

    let mut spans: BTreeMap<u32, (u32, f64)> = BTreeMap::new();
    if let Some(w) = resolve_array(doc, descendant.get(b"W").ok()) {
        let mut i = 0usize;
        while i < w.len() {
            let Some(first) = number(w.get(i)) else { break };
            let Ok(first) = u32::try_from(first as i64) else {
                break;
            };
            // Form one: `c [w1 w2 … wn]` — consecutive CIDs from c. Form two:
            // `c_first c_last w` — one width across a range. They interleave inside one array,
            // so the shape of the NEXT object decides which this is; a parser that assumed one
            // form would read the other's numbers as CIDs and silently produce garbage spans.
            match w.get(i + 1) {
                Some(lopdf::Object::Array(items)) => {
                    for (k, item) in items.iter().enumerate() {
                        if let Some(width) = number(Some(item)) {
                            let cid = first.saturating_add(k as u32);
                            spans.insert(cid, (cid, width));
                        }
                    }
                    i += 2;
                }
                Some(_) => {
                    let (Some(last), Some(width)) = (number(w.get(i + 1)), number(w.get(i + 2)))
                    else {
                        break;
                    };
                    let Ok(last) = u32::try_from(last as i64) else {
                        break;
                    };
                    if last >= first {
                        spans.insert(first, (last, width));
                    }
                    i += 3;
                }
                None => break,
            }
        }
    }

    WidthSource::Cid { spans, default }
}

/// `, BaseFontName` for a limitation detail, or nothing when the font declares none.
fn base_font_suffix(fd: &lopdf::Dictionary) -> String {
    fd.get(b"BaseFont")
        .ok()
        .and_then(|o| o.as_name().ok())
        .map(|n| format!(", {}", String::from_utf8_lossy(n)))
        .unwrap_or_default()
}

fn load_widths(
    doc: &lopdf::Document,
    fd: &lopdf::Dictionary,
    subtype: &str,
    id: &str,
) -> WidthSource {
    // v2.2-S3. **The dispatch that was missing.** A composite font's widths live somewhere else
    // entirely and are keyed by something else entirely; reading `/Widths` off a `Type0`
    // dictionary asks a question the format never answers there.
    if subtype == "Type0" {
        return load_cid_widths(doc, fd, id);
    }

    let first_char = fd.get(b"FirstChar").ok().and_then(|o| o.as_i64().ok());
    let widths = fd
        .get(b"Widths")
        .ok()
        .and_then(|o| resolve_array(doc, Some(o)))
        .map(|arr| {
            arr.iter()
                .map(|o| match o {
                    lopdf::Object::Integer(i) => *i as f64,
                    lopdf::Object::Real(r) => f64::from(*r),
                    _ => 0.0,
                })
                .collect::<Vec<f64>>()
        });

    match (first_char, widths) {
        (Some(fc), Some(w)) if !w.is_empty() => {
            // Type 3 widths are in glyph space and need /FontMatrix to reach text space.
            let type3_scale_x = if subtype == "Type3" {
                resolve_array(doc, fd.get(b"FontMatrix").ok()).and_then(|m| match m.first() {
                    Some(lopdf::Object::Real(r)) => Some(f64::from(*r)),
                    Some(lopdf::Object::Integer(i)) => Some(*i as f64),
                    _ => None,
                })
            } else {
                None
            };
            WidthSource::Widths {
                first_char: fc,
                widths: w,
                type3_scale_x,
            }
        }
        _ => WidthSource::Absent {
            reason: format!(
                "font /{id} ({subtype}{}) carries no /Widths array. The standard-14 built-in AFM \
                 metrics are not vendored by this profile, so the advance is unknown rather than \
                 assumed. Origins are unaffected — they come from the content stream.",
                base_font_suffix(fd),
            ),
        },
    }
}

// --- object helpers ---------------------------------------------------------------------

pub(crate) fn resolve_dict<'a>(
    doc: &'a lopdf::Document,
    obj: Option<&'a lopdf::Object>,
) -> Option<lopdf::Dictionary> {
    match obj? {
        lopdf::Object::Dictionary(d) => Some(d.clone()),
        lopdf::Object::Reference(r) => doc.get_object(*r).ok()?.as_dict().ok().cloned(),
        _ => None,
    }
}

/// Decision #78: the CID-to-Unicode mapping of the Adobe character collection a composite font's
/// descendant names in its `/CIDSystemInfo`, where this profile vendors one — under `/Identity-H`
/// only, where decision #78 scoped it. A font under `/Identity-V` writes down the page (§9.7.4.3),
/// by metrics this profile does not read, and its runs carry no advance and no box (decision #80).
fn collection_mapping(doc: &lopdf::Document, fd: &lopdf::Dictionary) -> Option<Arc<ToUnicode>> {
    if fd.get(b"Encoding").ok()?.as_name().ok()? != b"Identity-H" {
        return None;
    }
    let descendant = resolve_array(doc, fd.get(b"DescendantFonts").ok())
        .and_then(|arr| arr.first().and_then(|o| resolve_dict(doc, Some(o))))?;
    let info = resolve_dict(doc, descendant.get(b"CIDSystemInfo").ok())?;
    let string = |key: &[u8]| match info.get(key).ok()? {
        lopdf::Object::String(bytes, _) => Some(bytes.clone()),
        _ => None,
    };
    crate::cid_unicode::for_collection(&string(b"Registry")?, &string(b"Ordering")?)
}

pub(crate) fn resolve_array<'a>(
    doc: &'a lopdf::Document,
    obj: Option<&'a lopdf::Object>,
) -> Option<Vec<lopdf::Object>> {
    match obj? {
        lopdf::Object::Array(a) => Some(a.clone()),
        lopdf::Object::Reference(r) => doc.get_object(*r).ok()?.as_array().ok().cloned(),
        _ => None,
    }
}

/// Follow one indirect reference, if the object is one (v1-S6).
///
/// A page attribute may be written either way — `/Rotate 90` and `/Rotate 90 0 R` mean the same
/// thing — and a reader that handles only the direct form silently reads the indirect one as
/// absent. That is how a rotated page becomes an unrotated one, and every coordinate on it wrong.
pub(crate) fn resolve_object<'a>(
    doc: &'a lopdf::Document,
    obj: Option<&'a lopdf::Object>,
) -> Option<lopdf::Object> {
    match obj? {
        lopdf::Object::Reference(r) => doc.get_object(*r).ok().cloned(),
        other => Some(other.clone()),
    }
}

pub(crate) fn resolve_stream<'a>(
    doc: &'a lopdf::Document,
    obj: Option<&'a lopdf::Object>,
) -> Option<lopdf::Stream> {
    match obj? {
        lopdf::Object::Stream(s) => Some(s.clone()),
        lopdf::Object::Reference(r) => doc.get_object(*r).ok()?.as_stream().ok().cloned(),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **A `Uni*-UTF16` string splits as its codespace does** (decision #196): a surrogate pair is
    /// one four-byte code and its character; a high surrogate with no low one after it is a
    /// two-byte code and no character; a lone last byte is read as it stands, and counted.
    #[test]
    fn a_utf16_string_splits_by_its_codespace() {
        assert_eq!(
            utf16_codes(&[0xD8, 0x40, 0xDC, 0x00, 0x00, 0x41]),
            (vec![0xD840_DC00, 0x41], 0)
        );
        assert_eq!(unicode_char(0xD840_DC00), Some('\u{20000}'));
        assert_eq!(
            utf16_codes(&[0xD8, 0x40, 0x00, 0x41]),
            (vec![0xD840, 0x41], 0)
        );
        assert_eq!(unicode_char(0xD840), None);
        assert_eq!(utf16_codes(&[0x00, 0x41, 0x42]), (vec![0x41, 0x42], 1));
        assert_eq!(utf16_codes(&[0xD8, 0x40, 0xDC]), (vec![0xD840, 0xDC], 1));
    }

    /// An sfnt holding `tables`, each a tag and its bytes: enough for `skrifa` to open.
    fn sfnt(tables: &[(&[u8; 4], Vec<u8>)]) -> Vec<u8> {
        let count = tables.len() as u16;
        let mut out = vec![0, 1, 0, 0];
        out.extend_from_slice(&count.to_be_bytes());
        out.extend_from_slice(&[0; 6]);
        let mut offset = 12 + 16 * tables.len();
        for (tag, table) in tables {
            out.extend_from_slice(*tag);
            out.extend_from_slice(&[0; 4]);
            out.extend_from_slice(&(offset as u32).to_be_bytes());
            out.extend_from_slice(&(table.len() as u32).to_be_bytes());
            offset += table.len();
        }
        for (_, table) in tables {
            out.extend_from_slice(table);
        }
        out
    }

    /// A `head` table with `mac_style` at its offset 44.
    fn head(mac_style: u16) -> Vec<u8> {
        let mut t = vec![0u8; 54];
        t[0..4].copy_from_slice(&0x0001_0000u32.to_be_bytes());
        t[12..16].copy_from_slice(&0x5F0F_3CF5u32.to_be_bytes());
        t[18..20].copy_from_slice(&1000u16.to_be_bytes());
        t[44..46].copy_from_slice(&mac_style.to_be_bytes());
        t
    }

    /// A version-0 `OS/2` table with its weight class at offset 4 and its selection flags at 62.
    fn os2(weight: u16, selection: u16) -> Vec<u8> {
        let mut t = vec![0u8; 78];
        t[4..6].copy_from_slice(&weight.to_be_bytes());
        t[6..8].copy_from_slice(&5u16.to_be_bytes());
        t[62..64].copy_from_slice(&selection.to_be_bytes());
        t
    }

    /// **The program's own statement of its style** (`page-observations-v4`): `OS/2`'s weight class
    /// from 600 up, its italic or oblique bit, and with no `OS/2` table `head`'s macStyle bits.
    #[test]
    fn a_program_states_its_weight_and_slant() {
        assert_eq!(
            program_style(&sfnt(&[(b"OS/2", os2(600, 0))])),
            Some((true, false))
        );
        assert_eq!(
            program_style(&sfnt(&[(b"OS/2", os2(599, 0))])),
            Some((false, false))
        );
        assert_eq!(
            program_style(&sfnt(&[(b"OS/2", os2(400, 1))])),
            Some((false, true))
        );
        assert_eq!(
            program_style(&sfnt(&[(b"OS/2", os2(400, 1 << 9))])),
            Some((false, true))
        );
        assert_eq!(
            program_style(&sfnt(&[(b"head", head(1))])),
            Some((true, false))
        );
        assert_eq!(
            program_style(&sfnt(&[(b"head", head(2))])),
            Some((false, true))
        );
        assert_eq!(
            program_style(&sfnt(&[(b"head", head(0))])),
            Some((false, false))
        );
    }

    /// A font dictionary whose descriptor embeds `program` under `key`, as one document.
    fn style_of(key: &str, program: Option<Vec<u8>>, weight: Option<i64>) -> (bool, bool) {
        let mut doc = lopdf::Document::with_version("1.7");
        let mut desc = lopdf::Dictionary::new();
        desc.set("Type", lopdf::Object::Name(b"FontDescriptor".to_vec()));
        desc.set("Flags", lopdf::Object::Integer(32));
        if let Some(weight) = weight {
            desc.set("FontWeight", lopdf::Object::Integer(weight));
        }
        if let Some(program) = program {
            let id = doc.add_object(lopdf::Stream::new(lopdf::Dictionary::new(), program));
            desc.set(key, lopdf::Object::Reference(id));
        }
        let desc = doc.add_object(desc);
        let mut font = lopdf::Dictionary::new();
        font.set("Type", lopdf::Object::Name(b"Font".to_vec()));
        font.set("BaseFont", lopdf::Object::Name(b"AAAAAA+Face".to_vec()));
        font.set("FontDescriptor", lopdf::Object::Reference(desc));
        let (bold, italic, _) = font_style(&doc, &font, embedded_program(&doc, &font).as_deref());
        (bold, italic)
    }

    /// **The program a font embeds speaks for its style** (`page-observations-v4`), as
    /// `/FontFile2` and as an OpenType `/FontFile3`; the dictionary still speaks where the program
    /// says nothing, and a font that embeds none is read from its dictionary alone.
    #[test]
    fn a_font_s_embedded_program_speaks_for_its_style() {
        let bold = sfnt(&[(b"head", head(1))]);
        let italic = sfnt(&[(b"OS/2", os2(400, 1))]);
        assert_eq!(style_of("FontFile2", Some(bold), None), (true, false));
        assert_eq!(
            style_of("FontFile3", Some(italic.clone()), None),
            (false, true)
        );
        assert_eq!(style_of("FontFile3", Some(italic), Some(700)), (true, true));
        assert_eq!(style_of("FontFile2", None, None), (false, false));
        assert_eq!(
            style_of("FontFile", Some(sfnt(&[(b"head", head(1))])), None),
            (false, false)
        );
    }

    /// **A font states its weight class** (decision #64): its descriptor's `/FontWeight` first, its
    /// program's `OS/2` class next, a weight word in its name's style last — the longer word
    /// before the one it holds, and nothing from a name with no style part.
    #[test]
    fn a_font_states_its_weight_class() {
        for (name, weight) in [
            ("AAAAAA+NewFrank-Medium", Some(500)),
            ("Graphik-Regular", Some(400)),
            ("NimbusRomNo9L-Medi", Some(500)),
            ("NimbusRomNo9L-Regu", Some(400)),
            ("Lato-SemiBold", Some(600)),
            ("ITCAvantGardeGothicStd-Demi", Some(600)),
            ("Poppins-ExtraLight", Some(200)),
            ("Helvetica-BoldOblique", Some(700)),
            ("Arial,Bold", Some(700)),
            ("Roboto-LightItalic", Some(300)),
            ("Face-Italic", None),
            ("Futura", None),
        ] {
            assert_eq!(weight_word(name), weight, "{name}");
        }
        let weight_of = |program: Option<Vec<u8>>, stated: Option<i64>, name: &str| {
            let mut doc = lopdf::Document::with_version("1.7");
            let mut desc = lopdf::Dictionary::new();
            desc.set("Type", lopdf::Object::Name(b"FontDescriptor".to_vec()));
            desc.set("Flags", lopdf::Object::Integer(32));
            if let Some(w) = stated {
                desc.set("FontWeight", lopdf::Object::Integer(w));
            }
            if let Some(program) = program {
                let id = doc.add_object(lopdf::Stream::new(lopdf::Dictionary::new(), program));
                desc.set("FontFile2", lopdf::Object::Reference(id));
            }
            let desc = doc.add_object(desc);
            let mut font = lopdf::Dictionary::new();
            font.set("Type", lopdf::Object::Name(b"Font".to_vec()));
            font.set("BaseFont", lopdf::Object::Name(name.as_bytes().to_vec()));
            font.set("FontDescriptor", lopdf::Object::Reference(desc));
            font_style(&doc, &font, embedded_program(&doc, &font).as_deref()).2
        };
        let medium = sfnt(&[(b"OS/2", os2(500, 0))]);
        assert_eq!(
            weight_of(Some(medium.clone()), Some(300), "Face-Bold"),
            Some(300),
            "the descriptor"
        );
        assert_eq!(
            weight_of(Some(medium), None, "Face-Bold"),
            Some(500),
            "the program"
        );
        assert_eq!(weight_of(None, None, "Face-Bold"), Some(700), "the name");
        assert_eq!(weight_of(None, None, "Face"), None);
    }

    /// `OS/2` speaks for the program where it has one, and `head` only where it has none — as
    /// `skrifa` reads them; a program that is no font states nothing.
    #[test]
    fn os2_speaks_before_head_and_bytes_that_are_no_font_say_nothing() {
        let both = sfnt(&[(b"OS/2", os2(400, 0)), (b"head", head(1))]);
        assert_eq!(program_style(&both), Some((false, false)));
        assert_eq!(program_style(b"not a font"), None);
        assert_eq!(program_style(&[]), None);
    }

    /// A bare CFF program of one font, `Face`: `top` its Top DICT, `strings` its String INDEX —
    /// string ids 391 on, in order (Adobe Technical Note #5176, §10) — and an empty Global Subr
    /// INDEX, with a byte of the data a program holds after it.
    fn cff(top: &[u8], strings: &[&[u8]]) -> Vec<u8> {
        let index = |items: &[&[u8]]| {
            let mut out = (items.len() as u16).to_be_bytes().to_vec();
            if !items.is_empty() {
                out.push(1);
                let mut offset = 1;
                out.push(offset);
                for item in items {
                    offset += item.len() as u8;
                    out.push(offset);
                }
                items.iter().for_each(|item| out.extend_from_slice(item));
            }
            out
        };
        let mut out = vec![1, 0, 4, 1];
        for part in [index(&[b"Face"]), index(&[top]), index(strings), index(&[])] {
            out.extend(part);
        }
        out.push(0);
        out
    }

    /// A Top DICT entry naming the weight whose string id is `sid`, 108 to 1131: the operand in
    /// two bytes, then `Weight`'s operator, 4. Standard strings 384, 386, 387 and 390 are
    /// `Bold`, `Light`, `Medium` and `Semibold`.
    fn weight_entry(sid: u16) -> Vec<u8> {
        let v = sid - 108;
        vec![247 + (v >> 8) as u8, (v & 0xff) as u8, 4]
    }

    /// **A bare CFF program names its weight** (decision #93): its Top DICT's `Weight`, a standard
    /// string or one of its own. A Top DICT that names none — its `FullName` is no weight — or one
    /// that fails to parse before its `Weight` names nothing, nor do bytes that are no CFF, an
    /// sfnt's among them.
    #[test]
    fn a_bare_cff_program_names_its_weight() {
        let bold = cff(&weight_entry(384), &[]);
        assert_eq!(cff_weight(&bold).as_deref(), Some("Bold"));
        let heavy = cff(&weight_entry(391), &[b"Heavy"]);
        assert_eq!(cff_weight(&heavy).as_deref(), Some("Heavy"));
        assert_eq!(cff_weight(&cff(&[248, 20, 2], &[])), None);
        let broken = [[255].as_slice(), &weight_entry(384)].concat();
        assert_eq!(cff_weight(&cff(&broken, &[])), None);
        assert_eq!(cff_weight(&sfnt(&[(b"OS/2", os2(700, 0))])), None);
        assert_eq!(cff_weight(b"not a font"), None);
    }

    /// **A Type 1 program names its weight in its clear text** (decision #93): `/Weight` and the
    /// string after it. A `/FullName`, a weight that is no string, and anything past `eexec`,
    /// which the program encrypts, name nothing.
    #[test]
    fn a_type1_program_names_its_weight_in_its_clear_text() {
        let program = |info: &str| {
            format!(
                "%!PS-AdobeFont-1.0: Face 001.000\n/FontInfo 2 dict dup begin\n{info}\nend \
                 readonly def\ncurrentfile eexec\n"
            )
            .into_bytes()
        };
        let bold = program("/Weight (Bold) readonly def");
        assert_eq!(type1_weight(&bold).as_deref(), Some("Bold"));
        let spaced = program("/Weight  (Extra Bold) readonly def");
        assert_eq!(type1_weight(&spaced).as_deref(), Some("Extra Bold"));
        assert_eq!(type1_weight(&program("/FullName (Face Bold) def")), None);
        let unstrung = program("/Weight /Bold def /FullName (Face Bold) def");
        assert_eq!(type1_weight(&unstrung), None);
        let mut late = program("");
        late.extend_from_slice(b"/Weight (Bold) readonly def");
        assert_eq!(type1_weight(&late), None);
    }

    /// **A program's weight name states the class its letters name** (decision #93), but Medium
    /// only where the font's name says Medium too: `CMR10` and Helvetica call their book weight
    /// Medium, a subset tag's letters are no style, and `md` counts where a style opens with it.
    #[test]
    fn a_program_s_weight_name_states_its_class() {
        for (word, name, class) in [
            ("Bold", "AAAAAB+CMBX12", Some(700)),
            ("Extra Bold", "Futura-ExtBol", Some(800)),
            ("Semi-bold", "Face", Some(600)),
            ("Demi", "ITCFranklinGothicStd-Demi", Some(600)),
            ("UltraBlack", "Gotham-Ultra", Some(900)),
            ("Light", "JPMAMProLig", Some(300)),
            ("Regular", "BNPPSans", Some(400)),
            ("Ultra", "Gotham-Ultra", None),
            ("Normal", "Face", None),
            ("Medium", "AAAAAK+HelveticaNeueLTStd-Md", Some(500)),
            ("Medium", "AAAAAD+JPMAMProMed", Some(500)),
            ("Medium", "Gotham-Medium", Some(500)),
            ("Medium", "AAAAAC+CMR10", None),
            ("Medium", "Helvetica", None),
            ("Medium", "AMEDAB+Helvetica", None),
            ("Medium", "AAAAAA+CMDUNH10", None),
            ("Medium", "Face,Md", Some(500)),
            ("Medium", "HelveticaLTStd-Roman", None),
        ] {
            assert_eq!(
                stated_class(word, &[name.to_string()]),
                class,
                "{word} {name}"
            );
        }
    }

    /// **Where `skrifa` opens no program, the program's weight name speaks** (decision #93): a
    /// bare CFF `/FontFile3` or a Type 1 `/FontFile` naming Semibold, Bold or Heavy is bold, at
    /// that class; a Medium one is a class heavier only under a name that says Medium. A name whose
    /// style says a weight or a slant is read by that alone — `Degular-Regular` and
    /// `Degular-Italic`, whose programs name Extra-bold; `-Demi`, a class of 600, is bold — and the
    /// descriptor's `/FontWeight` stands before every other statement.
    #[test]
    fn a_program_skrifa_does_not_open_names_its_weight() {
        let style = |key: &str, program: Vec<u8>, stated: Option<i64>, name: &str| {
            let mut doc = lopdf::Document::with_version("1.7");
            let mut desc = lopdf::Dictionary::new();
            desc.set("Type", lopdf::Object::Name(b"FontDescriptor".to_vec()));
            desc.set("Flags", lopdf::Object::Integer(32));
            if let Some(w) = stated {
                desc.set("FontWeight", lopdf::Object::Integer(w));
            }
            let id = doc.add_object(lopdf::Stream::new(lopdf::Dictionary::new(), program));
            desc.set(key, lopdf::Object::Reference(id));
            let desc = doc.add_object(desc);
            let mut font = lopdf::Dictionary::new();
            font.set("Type", lopdf::Object::Name(b"Font".to_vec()));
            font.set("BaseFont", lopdf::Object::Name(name.as_bytes().to_vec()));
            font.set("FontDescriptor", lopdf::Object::Reference(desc));
            font_style(&doc, &font, embedded_program(&doc, &font).as_deref())
        };
        let named = |sid: u16| cff(&weight_entry(sid), &[]);
        let type1 = b"%!PS-AdobeFont-1.0: Face\n/Weight (Heavy) readonly def\ncurrentfile eexec\n";
        assert_eq!(
            style("FontFile3", named(384), None, "AAAAAA+Face"),
            (true, false, Some(700))
        );
        assert_eq!(
            style("FontFile3", named(390), None, "AAAAAA+Face"),
            (true, false, Some(600))
        );
        assert_eq!(
            style("FontFile", type1.to_vec(), None, "AAAAAA+Face"),
            (true, false, Some(900))
        );
        assert_eq!(
            style("FontFile3", named(387), None, "AAAAAA+Face-Md"),
            (false, false, Some(500))
        );
        assert_eq!(
            style("FontFile3", named(387), None, "AAAAAA+CMR10"),
            (false, false, None)
        );
        assert_eq!(
            style("FontFile3", named(386), None, "AAAAAA+Face-Medium"),
            (false, false, Some(500)),
            "the name's class, not the program's"
        );
        let misnamed = cff(&weight_entry(391), &[b"Extra-bold"]);
        assert_eq!(
            style(
                "FontFile3",
                misnamed.clone(),
                None,
                "AAAAAA+Degular-Regular"
            ),
            (false, false, Some(400))
        );
        assert_eq!(
            style("FontFile3", misnamed, None, "AAAAAA+Degular-Italic"),
            (false, true, None)
        );
        assert_eq!(
            style(
                "FontFile3",
                named(386),
                None,
                "AAAAAB+ITCFranklinGothicStd-Demi"
            ),
            (true, false, Some(600)),
            "a name's weight word of 600 is bold"
        );
        assert_eq!(
            style("FontFile3", named(384), Some(400), "AAAAAA+Face"),
            (true, false, Some(400)),
            "the descriptor's class before the program's"
        );
    }

    fn font_with(widths: WidthSource, ink: FontInk) -> Font {
        Font {
            id: "F1".into(),
            kind: FontKind::Simple,
            decoder: Decoder::Simple(SimpleEncoding::new(BaseEncoding::WinAnsi, BTreeMap::new())),
            widths,
            builtin_encoding_assumed: None,
            ink,
            bold: false,
            italic: false,
            weight: None,
            fallback: Default::default(),
            euro: Vec::new(),
        }
    }

    #[test]
    fn a_font_without_widths_reports_no_advance_rather_than_guessing() {
        let f = font_with(
            WidthSource::Absent {
                reason: "no /Widths".into(),
            },
            FontInk::Absent(GeometryAbsence::NotReportedByReader),
        );
        assert_eq!(
            f.advance_glyph_space(b'A' as u32),
            None,
            "an unknown advance is None, never a plausible default"
        );
    }

    #[test]
    fn widths_are_indexed_from_first_char() {
        let f = font_with(
            WidthSource::Widths {
                first_char: 65,
                widths: vec![500.0, 600.0, 700.0],
                type3_scale_x: None,
            },
            FontInk::Absent(GeometryAbsence::NotReportedByReader),
        );
        assert_eq!(f.advance_glyph_space(65), Some(0.5));
        assert_eq!(f.advance_glyph_space(67), Some(0.7));
        assert_eq!(f.advance_glyph_space(68), None, "past the array end");
        assert_eq!(f.advance_glyph_space(64), None, "before FirstChar");
    }

    #[test]
    fn type3_widths_use_the_font_matrix_scale() {
        let f = font_with(
            WidthSource::Widths {
                first_char: 1,
                widths: vec![600.0],
                type3_scale_x: Some(0.001),
            },
            FontInk::Absent(GeometryAbsence::NotReportedByReader),
        );
        assert_eq!(f.advance_glyph_space(1), Some(0.6));
    }

    /// The rule this whole module exists to protect.
    #[test]
    fn ink_is_never_derived_from_font_size() {
        let f = font_with(
            WidthSource::Absent { reason: "x".into() },
            FontInk::Absent(GeometryAbsence::NotReportedByReader),
        );
        // A 24pt font with no metrics gets no box, not a 24pt-tall one.
        let g = f.ink_box(72.0, 72.0, (100.0, 0.0), (0.0, -24.0), 24.0);
        assert_eq!(
            g,
            GeometryPresence::Absent(GeometryAbsence::NotReportedByReader)
        );
        assert!(g.measured().is_none());
    }

    #[test]
    fn measured_metrics_produce_a_real_box() {
        let f = font_with(
            WidthSource::Absent { reason: "x".into() },
            FontInk::Measured {
                ascent: 718.0,
                descent: -207.0,
                source: "font-descriptor",
            },
        );
        let g = f.ink_box(72.0, 100.0, (50.0, 0.0), (0.0, -10.0), 10.0);
        let r = g.measured().expect("a measured box");
        // Top is above the baseline (smaller y in a top-left system), bottom below.
        assert!(r.y0() < r.y1());
        assert_eq!(r.x0(), 7200);
        assert_eq!(r.x1(), 12200);
        // 718/1000 * 10pt = 7.18pt above the baseline -> 100 - 7.18 = 92.82pt -> 9282 centipoints
        assert_eq!(r.y0(), 9282);
        // -207/1000 * 10pt = -2.07 -> 100 + 2.07 = 102.07pt
        assert_eq!(r.y1(), 10207);
    }

    #[test]
    fn a_zero_width_run_gets_absence_not_a_degenerate_box() {
        let f = font_with(
            WidthSource::Absent { reason: "x".into() },
            FontInk::Measured {
                ascent: 718.0,
                descent: -207.0,
                source: "font-descriptor",
            },
        );
        assert!(f
            .ink_box(72.0, 100.0, (0.0, 0.0), (0.0, -10.0), 10.0)
            .measured()
            .is_none());
    }

    fn helvetica_metrics() -> Font {
        font_with(
            WidthSource::Absent { reason: "x".into() },
            FontInk::Measured {
                ascent: 718.0,
                descent: -207.0,
                source: "font-descriptor",
            },
        )
    }

    fn rect(g: GeometryPresence) -> [i64; 4] {
        let r = g
            .measured()
            .unwrap_or_else(|| panic!("a measured box, got {g:?}"));
        [r.x0(), r.y0(), r.x1(), r.y1()]
    }

    /// **The upright edges are the 0.57.0 expressions, bit for bit** (docs/22 §9 items 1 and 2).
    ///
    /// `envelope_pt` and `edges` rebuilt the arithmetic every upright box was quantized from, and a
    /// regrouping moves last bits that quantization can turn into a centipoint: over this grid's
    /// 128 distinct (origin, em, ascent-or-descent) edges, `oy − a·em/1000` changes 13 and
    /// `oy − a·(em/1000)` changes 7. The awkward values are deliberate — round ones survive any
    /// order.
    #[test]
    fn upright_edges_are_bitwise_the_legacy_expressions() {
        let origins = [72.12345, 611.98, 0.1 + 0.2, f64::from(350.3f32)];
        let ems = [9.96 * 0.24, 10.0, f64::from(7.97f32), 11.955];
        let metrics = [
            (718.0, -207.0),
            (891.0, -216.0),
            (683.0, -217.0),
            (905.0, -212.0),
        ];
        let widths = [0.24 * 123.456, 50.0];
        let mut compared = 0;
        for (i, &ox) in origins.iter().enumerate() {
            let oy = origins[(i + 1) % origins.len()];
            for &em in &ems {
                for &(ascent, descent) in &metrics {
                    for &w in &widths {
                        // Verbatim from 0.57.0's `ink_box`.
                        let legacy = (
                            ox,
                            oy - (ascent / GLYPH_SPACE_UNITS) * em,
                            ox + w,
                            oy - (descent / GLYPH_SPACE_UNITS) * em,
                        );
                        let (ascent_pt, descent_pt) = envelope_pt(ascent, descent, em);
                        let got = edges(ox, oy, true, w, false, ascent_pt, descent_pt);
                        for (g, l) in [
                            (got.0, legacy.0),
                            (got.1, legacy.1),
                            (got.2, legacy.2),
                            (got.3, legacy.3),
                        ] {
                            assert_eq!(
                                g.to_bits(),
                                l.to_bits(),
                                "origin ({ox}, {oy}) em {em} metrics {ascent}/{descent} width {w}"
                            );
                            compared += 1;
                        }
                    }
                }
            }
        }
        assert_eq!(compared, 512);
    }

    /// The box lies along whichever axis the pen travels, on the side the glyph tops point.
    #[test]
    fn the_box_follows_the_baseline_along_either_axis() {
        let f = helvetica_metrics();
        let at = |pen, up| rect(f.ink_box(100.0, 100.0, pen, up, 10.0));

        // Upright: +x, tops toward smaller y.
        assert_eq!(at((50.0, -0.0), (0.0, -10.0)), [10000, 9282, 15000, 10207]);
        // Upside down: −x, tops toward larger y.
        assert_eq!(at((-50.0, 0.0), (0.0, 10.0)), [5000, 9793, 10000, 10718]);
        // Mirrored: −x, tops still toward smaller y.
        assert_eq!(at((-50.0, 0.0), (0.0, -10.0)), [5000, 9282, 10000, 10207]);
        // Up the page (toward smaller y), tops toward smaller x.
        assert_eq!(at((0.0, -50.0), (-10.0, 0.0)), [9282, 5000, 10207, 10000]);
        // Down the page, tops toward larger x.
        assert_eq!(at((0.0, 50.0), (10.0, 0.0)), [9793, 10000, 10718, 15000]);
        // Down the page, tops toward smaller x.
        assert_eq!(at((0.0, 50.0), (-10.0, 0.0)), [9282, 10000, 10207, 15000]);
        // A sheared glyph axis — a fake italic — keeps the upright box.
        assert_eq!(at((50.0, 0.0), (2.0, -10.0)), [10000, 9282, 15000, 10207]);
        // A singular glyph matrix, its y axis along the baseline, takes the negative side, as
        // 0.57.0 put every box.
        assert_eq!(at((50.0, 0.0), (10.0, 0.0)), [10000, 9282, 15000, 10207]);
        assert_eq!(at((0.0, 50.0), (0.0, 10.0)), [9282, 10000, 10207, 15000]);

        // And the legacy golden, from its own origin.
        assert_eq!(
            rect(f.ink_box(72.0, 100.0, (50.0, 0.0), (0.0, -10.0), 10.0)),
            [7200, 9282, 12200, 10207]
        );
    }

    /// A baseline along neither axis has no box, and the tolerance is a corner bound.
    #[test]
    fn a_baseline_off_both_axes_has_no_box() {
        let f = helvetica_metrics();
        let up = (0.0, -10.0);
        let at = |pen, up| f.ink_box(100.0, 100.0, pen, up, 10.0);
        let off_axis = GeometryPresence::Absent(GeometryAbsence::NotAxisAligned);

        assert_eq!(at((35.36, -35.36), up), off_axis, "45 degrees");
        assert!(at((50.0, 0.0099), up).measured().is_some(), "just inside");
        assert_eq!(at((50.0, 0.0101), up), off_axis, "just outside");
        // A short run is judged by its corners across the baseline, not by the pen alone:
        // 0.009 × 7.18 is not under 0.01 × 2.2.
        assert_eq!(at((2.2, 0.009), up), off_axis, "the corner bound");
        assert_eq!(
            rect(at((2.2, 0.003), up)),
            [10000, 9282, 10220, 10207],
            "a short run inside the bound"
        );
        assert_eq!(
            rect(at((0.0099, 50.0), (10.0, 0.0))),
            [9793, 10000, 10718, 15000],
            "the bound holds along y too"
        );
        assert_eq!(
            at((0.0, 0.0), up),
            GeometryPresence::Absent(GeometryAbsence::NoInkToMeasure)
        );
        assert_eq!(
            at((f64::NAN, 0.0), up),
            GeometryPresence::Absent(GeometryAbsence::NotReportedByReader)
        );
        // An upright run whose rendered em overflowed has an unquantizable box, as through
        // 0.57.0 — not a turned baseline, which `0 × ∞` would otherwise read it as.
        assert_eq!(
            f.ink_box(100.0, 100.0, (50.0, 0.0), up, f64::INFINITY),
            GeometryPresence::Absent(GeometryAbsence::NotReportedByReader),
            "an overflowed envelope"
        );

        // A font without metrics answers for itself before any direction is looked at.
        let absent = font_with(
            WidthSource::Absent { reason: "x".into() },
            FontInk::Absent(GeometryAbsence::NotReportedByReader),
        );
        assert_eq!(
            absent.ink_box(100.0, 100.0, (35.0, 35.0), up, 10.0),
            GeometryPresence::Absent(GeometryAbsence::NotReportedByReader)
        );
    }

    #[test]
    fn simple_fonts_split_one_byte_per_code() {
        let f = font_with(
            WidthSource::Absent { reason: "x".into() },
            FontInk::Absent(GeometryAbsence::NotReportedByReader),
        );
        assert_eq!(f.split_codes(b"Hi"), (vec![0x48, 0x69], 0));
    }

    fn two_byte_cmap() -> ToUnicode {
        ToUnicode::parse(
            b"1 begincodespacerange <0000> <ffff> endcodespacerange
              1 beginbfchar <0041> <0061> endbfchar",
        )
        .unwrap()
    }

    /// **This golden reversed at v1-S6.1, and this note is the record.**
    ///
    /// It used to be `two_byte_codespaces_split_in_pairs`, and it asserted that a font whose
    /// decoder is a two-byte `ToUnicode` splits its string in pairs — for *any* font, because the
    /// width came from the decoder. That was the defect: PDF 32000-1 §9.6 gives a simple font
    /// single-byte codes unconditionally, and `/ToUnicode` maps codes to characters without any
    /// say in how a string is divided.
    ///
    /// The test was not wrong about the code; it was wrong about the rule, and it held the wrong
    /// rule in place for six slices while **2 827 font instances** were read two bytes at a time:
    /// 2 426 in `nist-sp-800-53r5`, 303 in `nist-sp-800-63b` and 98 in `cfpb-home-loan-toolkit`,
    /// with none in `irs-form-1040-2025` and none across the conformance synthetics.
    ///
    /// The figure is v1-S6.1's own measurement and it stands. What did not was the phrase
    /// *"across the three real corpus documents"*, repaired at v2-S13.3: **four** real documents
    /// were measured, the fourth contributing zero, and the three `fixtures/manifest.json`
    /// declares as the `benchmark` corpus are a *different* three — `cfpb-home-loan-toolkit`,
    /// which supplied 98 of these, is not among them, so read against the manifest's trio the
    /// number would have been 2 729. Naming the documents costs a line and cannot drift; a
    /// count of a set nobody can identify already had.
    #[test]
    fn a_simple_font_splits_one_byte_per_code_whatever_its_tounicode_says() {
        let mut f = font_with(
            WidthSource::Absent { reason: "x".into() },
            FontInk::Absent(GeometryAbsence::NotReportedByReader),
        );
        f.decoder = Decoder::ToUnicode(Arc::new(two_byte_cmap()));
        assert_eq!(f.kind, FontKind::Simple);
        assert_eq!(
            f.split_codes(&[0x00, 0x41, 0x00, 0x42]),
            (vec![0x00, 0x41, 0x00, 0x42], 0),
            "a two-byte codespace on a SIMPLE font changes nothing about how its string is split"
        );
    }

    /// The composite half, which is still the `ToUnicode` codespace — and declared as such.
    ///
    /// Not because that is right in general: §9.7.5 gives the width to the CMap named by
    /// `/Encoding`, and nothing here parses one. It agrees with `Identity-H` and is unverified
    /// otherwise, which is what `composite-font-codes-from-tounicode` exists to say out loud.
    #[test]
    fn a_composite_font_takes_its_width_from_the_cmap() {
        let mut f = font_with(
            WidthSource::Absent { reason: "x".into() },
            FontInk::Absent(GeometryAbsence::NotReportedByReader),
        );
        f.kind = FontKind::Composite;
        f.decoder = Decoder::ToUnicode(Arc::new(two_byte_cmap()));
        assert_eq!(
            f.split_codes(&[0x00, 0x41, 0x00, 0x42]),
            (vec![0x0041, 0x0042], 0)
        );
        // A lone trailing byte is read as a code of its own, as Ghostscript reads it, and counted.
        assert_eq!(f.split_codes(&[0x00, 0x41, 0x42]), (vec![0x0041, 0x42], 1));
    }

    /// An unlabelled font is simple, which is the conservative reading.
    #[test]
    fn a_font_with_no_recognised_subtype_is_simple() {
        for subtype in ["Type1", "TrueType", "Type3", "MMType1", "Unknown", ""] {
            assert_eq!(
                FontKind::from_subtype(subtype),
                FontKind::Simple,
                "`{subtype}` must split one byte per code"
            );
        }
        assert_eq!(FontKind::from_subtype("Type0"), FontKind::Composite);
    }

    #[test]
    fn an_unmapped_code_is_refused() {
        let f = font_with(
            WidthSource::Absent { reason: "x".into() },
            FontInk::Absent(GeometryAbsence::NotReportedByReader),
        );
        // WinAnsi 0x81 is unassigned.
        assert!(f.decode_code(0x81).is_err());
    }
    // --- v2.2-S3: the composite width table -------------------------------------------------

    /// `/W` array elements, spelled the way the array reads.
    ///
    /// `/W [ 1 [500 750] 5 7 250 ]` becomes `vec![n(1), a(&[500, 750]), n(5), n(7), n(250)]`, so
    /// a reader of these tests compares them against §9.7.4.3's two forms directly.
    fn n(v: i64) -> lopdf::Object {
        lopdf::Object::Integer(v)
    }
    fn a(v: &[i64]) -> lopdf::Object {
        lopdf::Object::Array(v.iter().copied().map(n).collect())
    }

    /// A `/Type0` font and its descendant, as one `lopdf::Document`.
    ///
    /// Built here rather than as a fixture because two cases below cannot both be one:
    /// `fixtures/engine/make_fixtures.py` gives every fixture exactly one font, and `/DW` present
    /// and `/DW` absent are different fonts. The fixture proves the whole path end to end; these
    /// prove the table.
    fn widths_of(encoding: &str, dw: Option<i64>, w: Option<Vec<lopdf::Object>>) -> WidthSource {
        let mut doc = lopdf::Document::with_version("1.7");
        let mut desc = lopdf::Dictionary::new();
        desc.set("Subtype", lopdf::Object::Name(b"CIDFontType2".to_vec()));
        if let Some(dw) = dw {
            desc.set("DW", lopdf::Object::Integer(dw));
        }
        if let Some(w) = w {
            desc.set("W", lopdf::Object::Array(w));
        }
        let id = doc.add_object(desc);

        let mut font = lopdf::Dictionary::new();
        font.set("Type", lopdf::Object::Name(b"Font".to_vec()));
        font.set("Subtype", lopdf::Object::Name(b"Type0".to_vec()));
        font.set(
            "Encoding",
            lopdf::Object::Name(encoding.as_bytes().to_vec()),
        );
        font.set(
            "DescendantFonts",
            lopdf::Object::Array(vec![lopdf::Object::Reference(id)]),
        );
        load_cid_widths(&doc, &font, "F1")
    }

    /// **Both `/W` forms, and they interleave inside one array** (PDF 32000-1 §9.7.4.3).
    ///
    /// A parser that knew one form would read the other's numbers as CIDs and build silently
    /// wrong spans — no error, no refusal, just a plausible advance for the wrong glyph. Both
    /// occur in the wild: 1 143 array-form and 810 range-form entries across the 200-document
    /// `opendataloader-bench` corpus.
    #[test]
    fn both_w_forms_are_read_and_may_interleave() {
        let w = widths_of(
            "Identity-H",
            Some(900),
            Some(vec![
                n(1),
                a(&[500, 750]),
                n(5),
                n(7),
                n(250),
                n(10),
                a(&[111]),
            ]),
        );
        assert!(matches!(w, WidthSource::Cid { .. }), "got {w:?}");

        // **Through `advance_glyph_space`, not through a local copy of it.** The first draft of
        // this test walked `spans` with its own `range(..=cid).next_back()` — a reimplementation
        // of the lookup it exists to check, which a mutant making the range end EXCLUSIVE
        // survived here and died only in the integration test. A guard that reads its own
        // subject through a private copy of the subject is this repository's recurring defect,
        // and writing one inside the slice that fixes an instance of it would be a poor joke.
        let f = font_with(w, FontInk::Absent(GeometryAbsence::NotReportedByReader));
        let at = |cid: u32| f.advance_glyph_space(cid).map(|a| a * GLYPH_SPACE_UNITS);
        assert_eq!(at(1), Some(500.0), "array form, first entry");
        assert_eq!(at(2), Some(750.0), "array form, second entry");
        assert_eq!(at(3), Some(900.0), "named by neither, so /DW");
        assert_eq!(at(5), Some(250.0), "range form, first CID");
        assert_eq!(
            at(7),
            Some(250.0),
            "range form, LAST CID — §9.7.4.3's range is INCLUSIVE at both ends"
        );
        assert_eq!(
            at(8),
            Some(900.0),
            "one past the range is /DW again, not 250"
        );
        assert_eq!(
            at(10),
            Some(111.0),
            "an array form AFTER a range form, in one array"
        );
    }

    /// **§9.7.4.3's default is 1000, and reading it is reading the document.**
    ///
    /// The one case the fixture cannot express, and the one a mutant survived while `/DW` was
    /// 1000 there: at that value an implementation that ignored the default entirely still
    /// produced the right number. An absent `/DW` is a declared value the same way an absent
    /// `/Encoding` on a simple font declares the built-in one — so this is not a guess, and a
    /// composite font under `/Identity-H` therefore has no width-absent case at all.
    #[test]
    fn the_spec_default_applies_when_dw_is_absent() {
        let w = widths_of("Identity-H", None, Some(vec![n(1), a(&[500])]));
        let WidthSource::Cid { spans, default } = &w else {
            panic!("expected Cid widths, got {w:?}")
        };
        assert_eq!(*default, 1000.0, "§9.7.4.3: \"Default value: 1000\"");
        assert_eq!(spans.len(), 1, "only what /W names is a span");

        // And with no `/W` at all the font is still fully described.
        let bare = widths_of("Identity-H", None, None);
        let WidthSource::Cid { spans, default } = &bare else {
            panic!("expected Cid widths, got {bare:?}")
        };
        assert!(spans.is_empty());
        assert_eq!(*default, 1000.0);
    }

    /// **Anything but Identity refuses, and says why.**
    ///
    /// `/W` is keyed by CID; the code→CID map is the `/Encoding` CMap, and this profile parses
    /// none. Returning widths anyway would produce a plausible number for the wrong glyph, which
    /// is the single failure a consumer cannot detect. The reason must also NOT be the
    /// standard-14 sentence — that was the wrong explanation printed on 50 of the 51 corpus
    /// documents that printed it.
    #[test]
    fn a_cmap_this_profile_cannot_read_refuses_rather_than_guessing() {
        for encoding in ["UniJIS-UCS2-H", "GBK-EUC-H", "90ms-RKSJ-H"] {
            let w = widths_of(encoding, Some(900), Some(vec![n(1), a(&[500])]));
            let WidthSource::Absent { reason } = &w else {
                panic!("{encoding} is not Identity and must refuse, got {w:?}")
            };
            assert!(reason.contains(encoding), "the reason names it: {reason}");
            assert!(
                reason.contains("not the standard-14 case"),
                "and disowns the AFM sentence: {reason}"
            );
        }
        // Identity-V maps codes to CIDs as Identity-H does, and is refused for its direction
        // instead (decision #80): its pen travels down the page by /W2 and /DW2, which nothing
        // here reads, so /W's horizontal widths are not its advance.
        let w = widths_of("Identity-V", Some(900), Some(vec![n(1), a(&[500])]));
        let WidthSource::Absent { reason } = &w else {
            panic!("an /Identity-V font has no advance this profile reads, got {w:?}")
        };
        assert!(
            reason.contains("/Identity-V, which writes down the page") && reason.contains("/W2"),
            "{reason}"
        );
        assert!(
            !reason.contains("parses no CMaps"),
            "its CIDs are known, its direction is not: {reason}"
        );
    }

    /// A `/Type0` with no descendant is malformed, and says that rather than blaming a table.
    #[test]
    fn a_composite_font_with_no_descendant_is_named_as_malformed() {
        let mut font = lopdf::Dictionary::new();
        font.set("Subtype", lopdf::Object::Name(b"Type0".to_vec()));
        font.set("Encoding", lopdf::Object::Name(b"Identity-H".to_vec()));
        let doc = lopdf::Document::with_version("1.7");
        let WidthSource::Absent { reason } = load_cid_widths(&doc, &font, "F1") else {
            panic!("no descendant, no widths")
        };
        assert!(reason.contains("/DescendantFonts"), "{reason}");
        assert!(
            reason.contains("malformed rather than this profile limited"),
            "the fault is the document's and the message says so: {reason}"
        );
    }

    /// A font dictionary with a descriptor carrying `flags`, and whatever `/Encoding` is given.
    fn symbolic_font(flags: i64, encoding: Option<lopdf::Object>) -> lopdf::Dictionary {
        let mut desc = lopdf::Dictionary::new();
        desc.set("Flags", lopdf::Object::Integer(flags));
        let mut fd = lopdf::Dictionary::new();
        fd.set("Subtype", lopdf::Object::Name(b"Type1".to_vec()));
        fd.set("BaseFont", lopdf::Object::Name(b"ABCDEF+CMEX10".to_vec()));
        fd.set("FontDescriptor", lopdf::Object::Dictionary(desc));
        if let Some(enc) = encoding {
            fd.set("Encoding", enc);
        }
        fd
    }

    /// **A symbolic font decoded through `StandardEncoding` says so** (v2.2-S6).
    ///
    /// PDF 32000-1 §9.6.6.2 gives that fallback to a NONSYMBOLIC font. Applying it to a symbolic
    /// one may produce the wrong character — CMEX10 code 90 is `integraldisplay` and arrives as
    /// `Z` — and until this the artifact reported `scalar_code_mismatch: false` and nothing else.
    #[test]
    fn a_symbolic_font_with_no_tounicode_and_no_base_declares_the_assumption() {
        let fd = symbolic_font(4, None);
        let font =
            load_font(&lopdf::Document::new(), "F1", &fd, &Default::default()).expect("loads");
        assert_eq!(
            font.builtin_encoding_assumed.as_deref(),
            Some("BaseFont ABCDEF+CMEX10"),
            "the assumption must be declared, and name the font it was made about"
        );
    }

    /// **A named base encoding is the document telling us which table to use**, so nothing is
    /// assumed and nothing is declared — even though the font is flagged symbolic.
    ///
    /// Not hypothetical: 4 of the 42 documents of a corpus whose fonts set the symbolic bit
    /// carry `/Encoding << /BaseEncoding /WinAnsiEncoding /Differences [...] >>`, and their text
    /// decodes correctly. A rule that fired on the flag alone would have libelled them.
    #[test]
    fn a_symbolic_font_that_names_a_base_encoding_declares_nothing() {
        let mut enc = lopdf::Dictionary::new();
        enc.set(
            "BaseEncoding",
            lopdf::Object::Name(b"WinAnsiEncoding".to_vec()),
        );
        let fd = symbolic_font(4, Some(lopdf::Object::Dictionary(enc)));
        let font =
            load_font(&lopdf::Document::new(), "F1", &fd, &Default::default()).expect("loads");
        assert_eq!(font.builtin_encoding_assumed, None);
    }

    /// **A `/BaseEncoding` this profile does not carry is refused** (review 2026-09-26), as the
    /// same name under `/Encoding` is. Read as StandardEncoding, MacExpert's `ff fi fl` came out as
    /// `V W X`.
    #[test]
    fn an_unknown_base_encoding_is_refused() {
        let mut enc = lopdf::Dictionary::new();
        enc.set(
            "BaseEncoding",
            lopdf::Object::Name(b"MacExpertEncoding".to_vec()),
        );
        let fd = symbolic_font(32, Some(lopdf::Object::Dictionary(enc)));
        let e = refusal_of(load_font(
            &lopdf::Document::new(),
            "F1",
            &fd,
            &Default::default(),
        ));
        assert_eq!(e.code(), "unsupported", "{e}");
        assert!(
            e.to_string().contains("/BaseEncoding /MacExpertEncoding"),
            "{e}"
        );
    }

    /// **A nonsymbolic font is exactly the case §9.6.6.2 licenses**, so it declares nothing.
    #[test]
    fn a_nonsymbolic_font_declares_nothing() {
        let fd = symbolic_font(32, None);
        let font =
            load_font(&lopdf::Document::new(), "F1", &fd, &Default::default()).expect("loads");
        assert_eq!(font.builtin_encoding_assumed, None);
    }

    /// **A descriptor claiming both flags is read as nonsymbolic**, because that is the reading
    /// under which the fallback this profile already applies is licensed.
    #[test]
    fn a_font_flagged_both_symbolic_and_nonsymbolic_declares_nothing() {
        let fd = symbolic_font(4 | 32, None);
        let font =
            load_font(&lopdf::Document::new(), "F1", &fd, &Default::default()).expect("loads");
        assert_eq!(font.builtin_encoding_assumed, None);
    }

    /// The refusal a font's encoding carries to the first string shown with it: the
    /// font itself loads, so a page that lists it and never draws with it is not refused.
    fn refusal_of(font: Result<Font, EngineError>) -> EngineError {
        font.expect("a font this profile cannot decode still loads")
            .refusal()
            .expect("and carries its refusal to the first string shown with it")
    }

    /// **An Identity CMap fails for a different reason than a predefined CJK one, and says so**
    /// (v2.2-S8) — and, since 2026-10-03, costs its runs and not the document.
    ///
    /// Both reach the same refusal, and until this slice both blamed the unvendored Adobe CJK
    /// set. That is true of `/GBK-EUC-H` and false of `/Identity-H`: §9.7.4.2 makes the identity
    /// CMap the identity, so nothing about it is missing. 8 of the 20 corpus documents that
    /// produce no artifact are the second kind, and the old message would have sent a reader
    /// after a dataset that could not have helped them.
    #[test]
    fn an_identity_cmap_does_not_blame_the_unvendored_cjk_set() {
        for name in [b"Identity-H".as_slice(), b"Identity-V".as_slice()] {
            let mut fd = lopdf::Dictionary::new();
            fd.set("Subtype", lopdf::Object::Name(b"Type0".to_vec()));
            fd.set("Encoding", lopdf::Object::Name(name.to_vec()));
            let font =
                load_font(&lopdf::Document::new(), "F1", &fd, &Default::default()).expect("loads");
            assert!(
                font.refusal().is_none(),
                "an identity font's runs are omitted and counted, not the document refused"
            );
            assert_eq!(
                font.split_codes(b"\x00\x41\x00\x42"),
                (vec![0x41, 0x42], 0),
                "the code is the CID, two bytes wide"
            );
            let detail = format!("{}", font.decode_code(0x41).unwrap_err());
            assert!(
                detail.contains("the code IS the CID"),
                "an identity CMap must be refused for its own reason: {detail}"
            );
            assert!(
                !detail.contains("are not vendored"),
                "an identity CMap needs no vendored data, so it must not blame it: {detail}"
            );
        }
    }

    /// **A genuine predefined CJK CMap still names the unvendored set**, which for it is the
    /// truthful answer.
    #[test]
    fn a_predefined_cjk_cmap_still_names_the_unvendored_set() {
        let mut fd = lopdf::Dictionary::new();
        fd.set("Subtype", lopdf::Object::Name(b"Type0".to_vec()));
        fd.set("Encoding", lopdf::Object::Name(b"GBK-EUC-H".to_vec()));
        let err = refusal_of(load_font(
            &lopdf::Document::new(),
            "F1",
            &fd,
            &Default::default(),
        ));
        let detail = format!("{err}");
        assert!(detail.contains("are not vendored"), "{detail}");
        assert!(!detail.contains("the code IS the CID"), "{detail}");
    }

    /// **An Adobe collection's CIDs read through Adobe's mapping** (decision #78): an
    /// `/Identity-H` font with no `/ToUnicode` whose descendant names `Adobe-Japan1` decodes CID 34
    /// as `A`; one naming `Adobe-Identity`, or another registry's `Japan1`, stays undecodable, its
    /// CIDs no published table's — and so does an `/Identity-V` one, which writes down the page.
    #[test]
    fn an_adobe_collection_s_cids_read_through_adobe_s_mapping() {
        for (encoding, registry, ordering, decoded) in [
            (
                b"Identity-H".as_slice(),
                b"Adobe".as_slice(),
                b"Japan1".as_slice(),
                Some("A"),
            ),
            (b"Identity-H", b"Adobe", b"Identity", None),
            (b"Identity-H", b"Other", b"Japan1", None),
            (b"Identity-V", b"Adobe", b"Japan1", None),
        ] {
            let mut info = lopdf::Dictionary::new();
            for (key, value) in [("Registry", registry), ("Ordering", ordering)] {
                info.set(
                    key,
                    lopdf::Object::String(value.to_vec(), lopdf::StringFormat::Literal),
                );
            }
            let mut descendant = lopdf::Dictionary::new();
            descendant.set("Subtype", lopdf::Object::Name(b"CIDFontType0".to_vec()));
            descendant.set("CIDSystemInfo", info);
            let mut fd = lopdf::Dictionary::new();
            fd.set("Subtype", lopdf::Object::Name(b"Type0".to_vec()));
            fd.set("Encoding", lopdf::Object::Name(encoding.to_vec()));
            fd.set(
                "DescendantFonts",
                lopdf::Object::Array(vec![lopdf::Object::Dictionary(descendant)]),
            );
            let font =
                load_font(&lopdf::Document::new(), "F1", &fd, &Default::default()).expect("loads");
            assert_eq!(font.split_codes(b"\x00\x22\x00\x23"), (vec![0x22, 0x23], 0));
            assert_eq!(
                font.decode_code(0x22).ok().as_deref(),
                decoded,
                "{encoding:?} {registry:?} {ordering:?}"
            );
            if encoding == b"Identity-V" {
                let detail = format!("{}", font.decode_code(0x22).unwrap_err());
                assert!(detail.contains("writes down the page"), "{detail}");
            }
        }
    }

    /// **A composite font whose `/Encoding` is an embedded CMap, and which has no `/ToUnicode`, is
    /// refused** (review 2026-09-26), as its `/Identity-H` sibling is. Read one byte at a time
    /// through StandardEncoding, CIDs 0x3441 0x245E 0x2447 came out as `4A$^$G`, `extracted`.
    #[test]
    fn a_composite_font_with_an_embedded_cmap_and_no_tounicode_is_refused() {
        let mut doc = lopdf::Document::new();
        let cmap = doc.add_object(lopdf::Stream::new(
            lopdf::Dictionary::new(),
            b"begincmap endcmap".to_vec(),
        ));
        let mut fd = lopdf::Dictionary::new();
        fd.set("Subtype", lopdf::Object::Name(b"Type0".to_vec()));
        fd.set("Encoding", lopdf::Object::Reference(cmap));
        let e = refusal_of(load_font(&doc, "F1", &fd, &Default::default()));
        assert_eq!(e.code(), "unsupported", "{e}");
        assert!(
            e.to_string()
                .starts_with("unsupported encoding: composite font /F1 names no CMap"),
            "{e}"
        );
    }

    /// **A `/ToUnicode` whose filter does not decode is refused, not parsed from its raw bytes**
    /// (review 2026-09-26). By the stream's own declaration those bytes are not the CMap. These
    /// map `A B C` to `Z Y X`, which a page read as until this, where Ghostscript draws `ABC`.
    #[test]
    fn a_tounicode_whose_filter_does_not_decode_is_refused() {
        let cmap = b"begincmap 1 begincodespacerange <00> <FF> endcodespacerange \
            3 beginbfchar <41> <005A> <42> <0059> <43> <0058> endbfchar endcmap";
        let font = |filter: Option<&str>| {
            let mut dict = lopdf::Dictionary::new();
            if let Some(filter) = filter {
                dict.set("Filter", lopdf::Object::Name(filter.as_bytes().to_vec()));
            }
            let mut fd = lopdf::Dictionary::new();
            fd.set("Subtype", lopdf::Object::Name(b"Type1".to_vec()));
            fd.set(
                "ToUnicode",
                lopdf::Object::Stream(lopdf::Stream::new(dict, cmap.to_vec())),
            );
            load_font(&lopdf::Document::new(), "F1", &fd, &Default::default())
        };
        // The control: unfiltered, the same bytes are the CMap the font uses.
        assert!(matches!(
            font(None).expect("loads").decoder,
            Decoder::ToUnicode(_)
        ));
        for filter in ["ASCIIHexDecode", "NoSuchDecode"] {
            let e = font(Some(filter)).expect_err("refused, not read as raw bytes");
            assert_eq!(e.code(), "unsupported", "{e}");
            assert!(
                e.to_string()
                    .starts_with("unsupported ToUnicode stream filter: /F1: "),
                "{e}"
            );
        }
    }

    /// **A `/CIDToGIDMap` stated and not read is not the identity** (decision #207). `lopdf` loads a
    /// stream whose `/Length` misses its `endstream` as its bare dictionary. Taken for the
    /// identity, or its filter's failure taken so, the program named another glyph's character for
    /// the code, where the document's own map is simply not known.
    #[test]
    fn a_cidtogidmap_that_was_not_read_is_not_the_identity() {
        use lopdf::{Dictionary, Object, Stream};
        let map = |filter: Option<&str>| {
            let mut dict = Dictionary::new();
            if let Some(filter) = filter {
                dict.set("Filter", Object::Name(filter.as_bytes().to_vec()));
            }
            Object::Stream(Stream::new(dict, vec![0, 0, 0, 2, 0, 1]))
        };
        let read = |cid_to_gid: Object| {
            let program = named_program(&[(3, 1, 0x41)], &["A", "B"]);
            let mut descriptor = Dictionary::new();
            let program = Object::Stream(Stream::new(Dictionary::new(), program));
            descriptor.set("FontFile2", program);
            let mut descendant = Dictionary::new();
            descendant.set("FontDescriptor", Object::Dictionary(descriptor));
            descendant.set("CIDToGIDMap", cid_to_gid);
            let mut fd = Dictionary::new();
            fd.set("Encoding", Object::Name(b"Identity-H".to_vec()));
            let doc = lopdf::Document::new();
            let program = embedded_program(&doc, &descendant);
            let descendants = vec![Object::Dictionary(descendant)];
            fd.set("DescendantFonts", Object::Array(descendants));
            fallback_map(&doc, &fd, "Type0", program.as_deref())
                .get(&1)
                .cloned()
        };
        assert_eq!(
            read(Object::Name(b"Identity".to_vec())).as_deref(),
            Some("A")
        );
        assert_eq!(read(map(None)).as_deref(), Some("B"));
        assert_eq!(read(Object::Dictionary(Dictionary::new())), None);
        assert_eq!(read(map(Some("NoSuchDecode"))), None);
    }

    /// A TrueType program whose `post` table, format 2, names glyph `i + 1` `names[i]`, and whose
    /// cmap holds, for each `(platform, encoding, first)` of `records`, a format 6 subtable mapping
    /// code `first + i` to glyph `i + 1`.
    fn named_program(records: &[(u16, u16, u16)], names: &[&str]) -> Vec<u8> {
        let n = names.len() as u16;
        let (count, length) = (records.len() as u16, 10 + 2 * n);
        let mut cmap: Vec<u8> = [0, count].iter().flat_map(|v| v.to_be_bytes()).collect();
        for (i, &(platform, encoding, _)) in records.iter().enumerate() {
            cmap.extend([platform, encoding].iter().flat_map(|v| v.to_be_bytes()));
            let offset = 4 + 8 * u32::from(count) + i as u32 * u32::from(length);
            cmap.extend_from_slice(&offset.to_be_bytes());
        }
        for &(_, _, first) in records {
            let mut sub: Vec<u16> = vec![6, length, 0, first, n];
            sub.extend(1..=n);
            cmap.extend(sub.iter().flat_map(|v| v.to_be_bytes()));
        }
        let mut post = 0x0002_0000u32.to_be_bytes().to_vec();
        post.extend_from_slice(&[0; 28]);
        post.extend_from_slice(&(n + 1).to_be_bytes());
        // `.notdef` from the standard Macintosh names, then each name a string of its own.
        post.extend_from_slice(&0u16.to_be_bytes());
        post.extend((258..258 + n).flat_map(u16::to_be_bytes));
        for name in names {
            post.push(name.len() as u8);
            post.extend_from_slice(name.as_bytes());
        }
        let mut maxp = 0x0000_5000u32.to_be_bytes().to_vec();
        maxp.extend_from_slice(&(n + 1).to_be_bytes());
        sfnt(&[(b"cmap", cmap), (b"maxp", maxp), (b"post", post)])
    }

    /// A simple font dictionary of `subtype` in the shape macOS Quartz writes: no `/Encoding`, a
    /// `/ToUnicode` mapping code `first + i` to the UTF-16 hex `unicode[i]`, and a descriptor
    /// setting the Symbolic flag and embedding `program` as its `/FontFile2`.
    fn mapped_dict(
        subtype: &str,
        first: u32,
        unicode: &[&str],
        program: Option<Vec<u8>>,
    ) -> lopdf::Dictionary {
        let entries: String = (first..)
            .zip(unicode)
            .map(|(code, hex)| format!("<{code:02X}> <{hex}> "))
            .collect();
        let cmap = format!(
            "begincmap 1 begincodespacerange <00> <FF> endcodespacerange {} beginbfchar \
             {entries}endbfchar endcmap",
            unicode.len()
        );
        let mut desc = lopdf::Dictionary::new();
        desc.set("Flags", 4);
        if let Some(program) = program {
            desc.set(
                "FontFile2",
                lopdf::Object::Stream(lopdf::Stream::new(lopdf::Dictionary::new(), program)),
            );
        }
        let mut fd = lopdf::Dictionary::new();
        fd.set("Subtype", lopdf::Object::Name(subtype.as_bytes().to_vec()));
        fd.set("FontDescriptor", lopdf::Object::Dictionary(desc));
        fd.set(
            "ToUnicode",
            lopdf::Object::Stream(lopdf::Stream::new(
                lopdf::Dictionary::new(),
                cmap.into_bytes(),
            )),
        );
        fd
    }

    /// **A TrueType glyph its own program names `Euro` reads as `€`, not its `/ToUnicode`'s `¤`**
    /// (decision #170). Mac OS 8.5 put the euro sign at Mac Roman's 0xDB, where Annex D.2 keeps
    /// `currency`, and a page macOS Quartz wrote declares `¤` for its subset program's `Euro` glyph.
    /// Only that: a code the map declares as anything else keeps it, a glyph named otherwise keeps
    /// `¤`, and so does a font that is not TrueType, has no program, or whose program has no Mac
    /// Roman cmap.
    ///
    /// And only in the shape PDF 32000-1 §9.6.6.4 reads by the code alone through that Mac Roman
    /// cmap: a symbolic font with no `/Encoding`, whose program has no (3,0) cmap to come first,
    /// whatever its (3,1) says. Elsewhere the declared `¤` stands by choice (QA rounds 1 and 2 on
    /// decision #170): a symbolic font with an `/Encoding`, which MuPDF reads by name, and a
    /// nonsymbolic one, read by name.
    #[test]
    fn a_glyph_its_program_names_euro_reads_as_the_euro_sign() {
        let declared = ["00A4", "00A4", "0041", "00A4", "00A4"];
        let names = ["Euro", "currency", "Euro", "uni20AC", "Euro.alt"];
        let read = |fd: &lopdf::Dictionary, first: u32| -> Vec<String> {
            let font = load_font(&lopdf::Document::new(), "F1", fd, &Default::default());
            let font = font.expect("loads");
            (first..first + 5)
                .map(|code| font.decode_code(code).expect("mapped").to_string())
                .collect()
        };
        let mac = |first: u16| Some(named_program(&[(1, 0, first)], &names));
        let euro = ["€", "¤", "A", "€", "€"];
        assert_eq!(
            read(&mapped_dict("TrueType", 0x21, &declared, mac(0x21)), 0x21),
            euro
        );
        assert_eq!(
            read(&mapped_dict("TrueType", 0xDB, &declared, mac(0xDB)), 0xDB),
            euro,
            "Mac OS 8.5's own position"
        );
        let beside = named_program(&[(1, 0, 0x21), (3, 1, 0xA3)], &names);
        assert_eq!(
            read(&mapped_dict("TrueType", 0x21, &declared, Some(beside)), 0x21),
            euro,
            "a symbolic font's code goes through (1,0) where no (3,0) comes first, whatever (3,1) says"
        );
        // A simple font names no `/DescendantFonts`; one that does is still read by its own program.
        let mut stray = mapped_dict("TrueType", 0x21, &declared, mac(0x21));
        let descendant = lopdf::Object::Dictionary(lopdf::Dictionary::new());
        stray.set("DescendantFonts", vec![descendant]);
        assert_eq!(read(&stray, 0x21), euro, "its own program");
        let standing = ["¤", "¤", "A", "¤", "¤"];
        for (fd, why) in [
            (
                mapped_dict("Type1", 0x21, &declared, mac(0x21)),
                "not a TrueType font",
            ),
            (mapped_dict("TrueType", 0x21, &declared, None), "no program"),
            (
                mapped_dict(
                    "TrueType",
                    0x21,
                    &declared,
                    Some(named_program(&[(3, 1, 0x21)], &names)),
                ),
                "only the program's Mac Roman cmap is read",
            ),
            (
                // Code 0x21 selects 0xF021 through (3,0), glyph 2: `currency`.
                mapped_dict(
                    "TrueType",
                    0x21,
                    &declared,
                    Some(named_program(&[(1, 0, 0x21), (3, 0, 0xF020)], &names)),
                ),
                "a symbolic font's (3,0) cmap comes first",
            ),
        ] {
            assert_eq!(read(&fd, 0x21), standing, "{why}");
        }
        let mut differences = lopdf::Dictionary::new();
        differences.set(
            "Differences",
            vec![33.into(), lopdf::Object::Name(b"currency".to_vec())],
        );
        for (encoding, first) in [
            (lopdf::Object::Dictionary(differences), 0x21),
            (lopdf::Object::Name(b"MacRomanEncoding".to_vec()), 0xDB),
        ] {
            let mut fd = mapped_dict("TrueType", first, &declared, mac(first as u16));
            fd.set("Encoding", encoding);
            assert_eq!(
                read(&fd, first),
                standing,
                "a symbolic font with an /Encoding keeps ¤: MuPDF reads it by name"
            );
        }
        // A full system font: (1,0) names 0xDB's glyph `Euro`, (3,1) names U+00A4's `currency`.
        let mut fd = mapped_dict(
            "TrueType",
            0xDB,
            &declared,
            Some(named_program(&[(1, 0, 0xDB), (3, 1, 0xA3)], &names)),
        );
        if let Ok(lopdf::Object::Dictionary(desc)) = fd.get_mut(b"FontDescriptor") {
            desc.set("Flags", 32);
        }
        assert_eq!(
            read(&fd, 0xDB),
            standing,
            "a nonsymbolic font selects by name"
        );
    }

    /// A font reading the euro sign keeps the `/ToUnicode` every font naming its stream shares:
    /// one parse, charged once (review 2026-09-26). QA round 1 on decision #170 found each
    /// font name costing a copy of a million-mapping map.
    #[test]
    fn a_font_reading_the_euro_sign_shares_its_tounicode() {
        let names = ["Euro"];
        let mut fd = mapped_dict(
            "TrueType",
            0x21,
            &["00A4"],
            Some(named_program(&[(1, 0, 0x21)], &names)),
        );
        let mut doc = lopdf::Document::new();
        let stream = doc.add_object(fd.get(b"ToUnicode").expect("set").clone());
        fd.set("ToUnicode", lopdf::Object::Reference(stream));
        let cache = crate::cmap::ToUnicodeCache::default();
        let fonts = ["F1", "F2"].map(|id| load_font(&doc, id, &fd, &cache).expect("loads"));
        let [Decoder::ToUnicode(a), Decoder::ToUnicode(b)] = fonts.each_ref().map(|f| &f.decoder)
        else {
            panic!("both decode through the /ToUnicode");
        };
        assert!(Arc::ptr_eq(a, b), "one parse, shared");
        for font in &fonts {
            assert_eq!(font.decode_code(0x21).expect("mapped"), "€");
        }
    }

    /// A Type 3 font dictionary: code 97, width 500, an optional `/FontMatrix`, an optional
    /// descriptor stating Ascent 700 / Descent -200, and an optional `/BaseFont`.
    fn type3_font(
        matrix: Option<Vec<lopdf::Object>>,
        descriptor: bool,
        base_font: Option<&str>,
    ) -> lopdf::Dictionary {
        let mut fd = lopdf::Dictionary::new();
        fd.set("Subtype", lopdf::Object::Name(b"Type3".to_vec()));
        fd.set("FirstChar", lopdf::Object::Integer(97));
        fd.set(
            "Widths",
            lopdf::Object::Array(vec![lopdf::Object::Integer(500)]),
        );
        if let Some(m) = matrix {
            fd.set("FontMatrix", lopdf::Object::Array(m));
        }
        if descriptor {
            let mut desc = lopdf::Dictionary::new();
            desc.set("Ascent", lopdf::Object::Integer(700));
            desc.set("Descent", lopdf::Object::Integer(-200));
            fd.set("FontDescriptor", lopdf::Object::Dictionary(desc));
        }
        if let Some(name) = base_font {
            fd.set("BaseFont", lopdf::Object::Name(name.as_bytes().to_vec()));
        }
        fd
    }

    /// A matrix array: whole entries as integers, the rest as reals.
    fn matrix(entries: &[f32]) -> Vec<lopdf::Object> {
        entries
            .iter()
            .map(|&v| {
                if v.fract() == 0.0 {
                    lopdf::Object::Integer(v as i64)
                } else {
                    lopdf::Object::Real(v)
                }
            })
            .collect()
    }

    /// **A Type 3 font keeps its envelope only where every reading of it agrees** (docs/22 §9
    /// item 6).
    ///
    /// Nothing in a Type 3 font says which units its descriptor uses. The specification reads it in
    /// the font's own glyph space; LibreOffice 7.5-7.6 writes thousandths of text space under a
    /// 1/UPEM matrix. The two agree only when the matrix's vertical is the 1000-unit default
    /// (b = 0, d = 0.001, f = 0). Mapping through the matrix would be wrong on LibreOffice, and
    /// reading thousandths regardless of the matrix wrong on p20, so elsewhere the envelope is
    /// refused. b, d and f take no tolerance, and a matrix held as an indirect object is resolved.
    #[test]
    fn a_type3_font_keeps_an_envelope_only_where_its_font_matrix_vertical_is_the_default() {
        let load = |m: Option<Vec<lopdf::Object>>| {
            load_font(
                &lopdf::Document::new(),
                "F1",
                &type3_font(m, true, None),
                &Default::default(),
            )
            .expect("loads")
        };
        let kept = FontInk::Measured {
            ascent: 700.0,
            descent: -200.0,
            source: "font-descriptor",
        };
        for (label, m) in [
            ("default", Some(matrix(&[0.001, 0.0, 0.0, 0.001, 0.0, 0.0]))),
            ("no /FontMatrix", None),
            (
                "a, c and e set",
                Some(matrix(&[0.0008, 0.0, 0.0002, 0.001, 5.0, 0.0])),
            ),
        ] {
            assert_eq!(load(m).ink, kept, "{label}: the vertical is the default");
        }

        let refused: Vec<(&str, Vec<lopdf::Object>)> = vec![
            ("p20", matrix(&[0.01, 0.0, 0.0, 0.01, 0.0, 0.0])),
            (
                "LibreOffice 7.5",
                matrix(&[0.000_488_281_25, 0.0, 0.0, 0.000_488_281_25, 0.0, 0.0]),
            ),
            ("Integer", matrix(&[1.0, 0.0, 0.0, 1.0, 0.0, 0.0])),
            ("shear-b", matrix(&[0.001, 0.0001, 0.0, 0.001, 0.0, 0.0])),
            ("Skia flip", matrix(&[0.001, 0.0, 0.0, -0.001, 0.0, 0.0])),
            ("offset-f", matrix(&[0.001, 0.0, 0.0, 0.001, 0.0, 0.1])),
            (
                "b just off zero",
                matrix(&[0.001, f32::MIN_POSITIVE, 0.0, 0.001, 0.0, 0.0]),
            ),
            (
                "f just off zero",
                matrix(&[0.001, 0.0, 0.0, 0.001, 0.0, f32::MIN_POSITIVE]),
            ),
            (
                "near-default",
                matrix(&[0.001, 0.0, 0.0, 0.000_999_99, 0.0, 0.0]),
            ),
            ("four elements", matrix(&[0.001, 0.0, 0.0, 0.001])),
            (
                "seven numbers",
                matrix(&[0.001, 0.0, 0.0, 0.001, 0.0, 0.0, 0.0]),
            ),
            ("seven with a name", {
                let mut m = matrix(&[0.001, 0.0, 0.0]);
                m.push(lopdf::Object::Name(b"n".to_vec()));
                m.extend(matrix(&[0.001, 0.0, 0.0]));
                m
            }),
        ];
        for (label, m) in refused {
            let font = load(Some(m));
            assert_eq!(
                font.ink,
                FontInk::Absent(GeometryAbsence::NotReportedByReader),
                "{label}: the file does not say which units its envelope is in"
            );
            if label == "p20" {
                assert!(
                    matches!(
                        font.widths,
                        WidthSource::Widths { type3_scale_x: Some(sx), .. }
                            if sx == f64::from(0.01_f32)
                    ),
                    "the gate touches the envelope only; widths still go through the matrix: {:?}",
                    font.widths
                );
            }
        }

        let mut doc = lopdf::Document::new();
        let p20 = matrix(&[0.01, 0.0, 0.0, 0.01, 0.0, 0.0]);
        let p20 = doc.add_object(lopdf::Object::Array(p20));
        let mut fd = type3_font(None, true, None);
        fd.set("FontMatrix", lopdf::Object::Reference(p20));
        assert_eq!(
            load_font(&doc, "F1", &fd, &Default::default())
                .expect("loads")
                .ink,
            FontInk::Absent(GeometryAbsence::NotReportedByReader),
            "p20's matrix as an indirect object is resolved, as `load_widths` resolves it"
        );
    }

    /// **Decision #22's standard-14 envelope is refused too**: the gate asks which units a Type 3
    /// font's glyph space leaves an envelope in, not which step supplied it. At the default matrix
    /// it is kept, as #22 gives it.
    #[test]
    fn a_type3_font_named_for_a_standard_14_face_gets_no_envelope_under_a_non_default_matrix() {
        let load = |entries: &[f32]| {
            let fd = type3_font(Some(matrix(entries)), false, Some("Helvetica"));
            load_font(&lopdf::Document::new(), "F1", &fd, &Default::default()).expect("loads")
        };
        assert_eq!(
            load(&[0.01, 0.0, 0.0, 0.01, 0.0, 0.0]).ink,
            FontInk::Absent(GeometryAbsence::NotReportedByReader),
            "3c runs after 3b, so the AFM fill is refused with the rest"
        );
        assert!(
            matches!(
                load(&[0.001, 0.0, 0.0, 0.001, 0.0, 0.0]).ink,
                FontInk::Measured { .. }
            ),
            "at the default matrix decision #22's envelope stands"
        );
    }

    /// **Only a Type 3 font's `/FontMatrix` is read.** The key means nothing on any other font.
    #[test]
    fn a_font_matrix_on_any_other_font_is_never_read() {
        let mut desc = lopdf::Dictionary::new();
        desc.set("Ascent", lopdf::Object::Integer(718));
        desc.set("Descent", lopdf::Object::Integer(-207));
        let mut fd = lopdf::Dictionary::new();
        fd.set("Subtype", lopdf::Object::Name(b"Type1".to_vec()));
        fd.set(
            "FontMatrix",
            lopdf::Object::Array(matrix(&[0.01, 0.0, 0.0, 0.01, 0.0, 0.0])),
        );
        fd.set("FontDescriptor", lopdf::Object::Dictionary(desc));
        let kept = FontInk::Measured {
            ascent: 718.0,
            descent: -207.0,
            source: "font-descriptor",
        };
        let font =
            load_font(&lopdf::Document::new(), "F1", &fd, &Default::default()).expect("loads");
        assert_eq!(font.ink, kept, "Type1");
        fd.remove(b"Subtype");
        let font =
            load_font(&lopdf::Document::new(), "F1", &fd, &Default::default()).expect("loads");
        assert_eq!(font.ink, kept, "no /Subtype");
    }
}
