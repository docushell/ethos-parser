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

//! The content-stream interpreter (`docs/history/05-MILESTONES.md` M3).
//!
//! # Exhaustive dispatch, and what that buys
//!
//! [`Interpreter::run`] matches on [`Operator`] with **no wildcard arm**. Three consequences:
//!
//! 1. Adding a variant to `Operator` without handling it here is a **compile error**.
//! 2. A token that is not in the table is a **hard error** naming it — never a skip.
//! 3. Operators this profile does not need for text are *named* and acknowledged, so "we do not
//!    care about `rg`" is a decision in the source rather than an accident of a `_ =>` arm.
//!
//! pdf-inspector's match omits the `"` show-text operator entirely: its text vanishes, adjacent
//! runs merge with corrupt geometry, and the output is still well-formed JSON — undetectable
//! downstream (parity checklist P6). That failure is only possible with a permissive default.

use ethos_parser_core::EngineError;

use std::sync::Arc;

use crate::fonts::Font;
use crate::form_xobjects::{Form, FormResolver, Lookup, MAX_FORM_DEPTH};
use crate::ops::Operator;
use crate::text_state::{Fill, GraphicsState, Matrix, TextState};

/// How much a `TJ` adjustment must open a gap before it counts as a word space.
///
/// In thousandths of an em, negative meaning "move right". −180 is roughly a fifth of an em: wide
/// enough that ordinary kerning and justification tracking do not trip it, narrow enough to catch
/// a real inter-word gap.
///
/// Changing it changes output, so it is calibration and a `parser_version` event — the same
/// reasoning as [`crate::thresholds`].
pub const TJ_SPACE_GAP_THOUSANDTHS: f64 = -180.0;

/// A gap only ever *opens* to the right, so the threshold must be negative. A `const` assertion
/// rather than a test: comparing two constants is decided at compile time, so a runtime
/// `assert!` would be optimized away and prove nothing.
const _: () = assert!(
    TJ_SPACE_GAP_THOUSANDTHS < 0.0,
    "a positive TJ adjustment closes a gap and must never synthesize a space"
);

/// A glyph of a string shown a run per glyph (decision #102): the origin it is drawn from, as
/// [`ShownText::origin`] is, and its own travel, in the space [`ShownText::displacement`] is
/// carried from.
type Glyph = ((f64, f64), (f64, f64));

/// One decoded show-text event — or one glyph of it, under decision #102's spacing — before it
/// becomes a node.
#[derive(Debug, Clone)]
pub struct ShownText {
    /// Decoded characters.
    pub text: String,
    /// Codes that produced them.
    pub codes: Vec<u32>,
    /// How many characters each code decoded to, aligned with [`Self::codes`]: a ligature
    /// code's several, a code its map sends to nothing none. A space this reader inserts after
    /// the run is a character of [`Self::text`] and of no code. The right-to-left rule
    /// (`crate::bidi`) reads it to keep each glyph's characters whole.
    pub code_chars: Vec<usize>,
    /// Baseline origin in **user space**, before the page transform.
    pub origin: (f64, f64),
    /// Advance in user space, or `None` when the font carries no widths.
    ///
    /// A length along the text matrix's x only, scaled by `ctm.x_scale()`: it keeps no direction,
    /// so a run turned by its text matrix advances 0 or less here. [`Self::displacement`] is the
    /// same travel as a vector, and it is what a box is built from.
    pub advance: Option<f64>,
    /// The pen's travel over the run in **user space**, as a vector, or `None` exactly when
    /// [`Self::advance`] is.
    ///
    /// PDF 32000-1 §9.4.4 moves the text matrix by `[1 0 0 1 tx 0] × Tm` after each glyph, so the
    /// travel is a text-space vector that the text matrix turns and the CTM carries on. Summing
    /// only `Tm.e` kept its x and lost its y, and `ctm.x_scale()` kept the CTM's length and lost
    /// its direction: text drawn up the page advanced 0, and text drawn under a turned CTM got a
    /// box along x. On upright text this is bit for bit `(advance, ±0)`.
    ///
    /// A glyph of a string set under character spacing of an em or more travels its own width
    /// alone, here and in [`Self::advance`]: the spacing after it is a gap between runs (decision
    /// #102).
    pub displacement: Option<(f64, f64)>,
    /// The rendered glyph's y axis in user space: the text rendering matrix's second row,
    /// `(c, d)`.
    ///
    /// Which side of the baseline the ascent lies on. Upright glyphs point it +y.
    pub glyph_up: (f64, f64),
    /// The same advance, per code, in the same space — or `None` on the same condition.
    ///
    /// **Aligned with [`Self::codes`], not with [`Self::text`].** The *n*th entry is the advance of
    /// the *n*th code, and a code may decode to more than one character (a ligature code, or any
    /// `ToUnicode` entry mapping to a string), so indexing this by a character offset is wrong on
    /// any run holding such a code. `extract.rs`'s `scalar_code_mismatch` is not the test for that:
    /// it compares two counts, so a synthesized space sets it on a run whose codes are all single,
    /// and a code whose `ToUnicode` destination is empty — which `cmap.rs` accepts — decodes to no
    /// character and can offset one that decodes to several. [`Self::code_chars`] records how
    /// many characters each code produced.
    ///
    /// `Some` only when [`Self::advance`] is `Some`, and then `len() == codes.len()` and the
    /// entries sum to it. The two travel together because a code with no width advances nothing
    /// and contributes no entry: a partial vector would look complete and silently misalign every
    /// entry after the gap.
    ///
    /// Nothing on the wire reads this yet. It exists because the per-glyph deltas are already
    /// computed here and summing them away is lossy, and a sub-run box cannot be recovered
    /// afterwards from the total.
    pub code_advances: Option<Vec<f64>>,
    /// Font resource name, or for a run drawn inside a form the resource path to it (`Xf1/F1`).
    pub font_id: String,
    /// Font size in text space — the raw `Tf` operand, as the document states it.
    ///
    /// **Not the rendered size**, and not what an ink box may be built from. A page may set
    /// `Tf /F 1` and carry the type size in the text matrix or the CTM, in which case this is 1
    /// and the glyphs are 10pt. Use [`Self::em_scale_pt`] for anything geometric; this stays the
    /// operand because the operand is what the document says.
    pub font_size: f64,
    /// The rendered height of one em, in the same space as [`Self::origin`].
    ///
    /// The vertical scale of the text rendering matrix — `Tfs` composed with the text matrix and
    /// the CTM, per §9.4.4 — so ascent and descent scaled by this land in the space the origin is
    /// already in. `origin` is `(trm.e, trm.f)` and the box's length along its baseline is
    /// [`Self::displacement`], carried through the CTM; this is the third side of that same
    /// triangle, and without it the box's height and width were in different spaces.
    pub em_scale_pt: f64,
    /// Marked-content id in force, if any.
    pub mcid: Option<i64>,
    /// Whether **any** enclosing marked-content sequence is an `/Artifact` (v1-S3).
    ///
    /// The whole stack, not the innermost frame: an artifact sequence with a `/Span` nested
    /// inside it is still artifact content, and asking only the innermost frame would call that
    /// span body text.
    pub artifact: bool,
    /// Indices into `text` this reader inserted.
    pub synthesized_indices: Vec<u32>,
    /// The text rendering mode in force when this run was shown (v1-S6).
    ///
    /// `Tr` was tracked in the text state from v0 onward and **read by nothing** — so a run
    /// painted in mode 3 arrived at a consumer indistinguishable from visible prose. The text was
    /// never dropped, which is the half that mattered; what was missing is that anyone could
    /// tell. This carries the mode out of the interpreter so extraction can flag it.
    pub render_mode: i64,
    /// The index, in the slice [`Interpreter::run`] received, of the operation that showed this
    /// text (auto-tagging S2).
    ///
    /// The writer's join key back into the page's content stream: a `Tj` is one operation and
    /// one run, a `TJ` is one operation and as many runs as it holds strings, and a string set
    /// under character spacing of an em or more is as many runs as it has glyphs (decision #102),
    /// so several runs may share one index and no index is ever skipped by a run that was shown. Crate-private
    /// and never on the wire — `TextRun` does not carry it and `ExtractArtifact` does not change
    /// (docs/23-AUTO-TAGGING-SCOPE.md §6); it leaves this crate only through
    /// `extract::extract_with_positions`.
    ///
    /// A run drawn inside a form XObject carries the index of the page's `Do` that drew the form.
    pub(crate) op_index: usize,
    /// The font that drew it. A run drawn inside a form XObject is named by the resource path that
    /// reaches its font (`Xf1/F1`), which the page's fonts do not hold; this is the font itself
    /// (`docs/30-FORM-XOBJECTS-SCOPE.md` §5).
    pub(crate) font: Arc<Font>,
    /// Whether it was drawn inside a form XObject, where the tag writer has no operator of the
    /// page's to mark (`docs/30-FORM-XOBJECTS-SCOPE.md` §8).
    pub(crate) in_form: bool,
    /// Whether its origin lies outside the rectangle the page clips to (decision #105): the chart
    /// rules read no such run.
    pub(crate) clipped: bool,
    /// What the optional content it lies in makes of it (decision #139): `Off` where an enclosing
    /// `BDC /OC` or form names a group the document's default configuration switches off.
    pub(crate) layer: Option<crate::layers::Layer>,
    /// Whether it is filled in the colour of what lies beneath it (decision #139): see
    /// [`Interpreter::fill_matches_background`].
    pub(crate) fill_matches_background: bool,
    /// Whether, drawn in rendering mode 7, it clips paint drawn after it before the graphics state
    /// that holds the clip is restored (decision #139): a fill, a stroke, an image, a shading or
    /// text painted through it, which makes its glyphs visible.
    pub(crate) clips_paint: bool,
}

/// One image XObject a page painted with `Do`, in **user space** (v1-S6).
///
/// The rectangle is the current transformation matrix applied to the unit square every PDF image
/// is defined on (32000-1 §8.9.5.2), so it is the area the placement actually covered — not the
/// bitmap's pixel dimensions, which are a different quantity in different units.
#[derive(Debug, Clone, PartialEq)]
pub struct ImagePlacement {
    /// The XObject's own object id, so a consumer can tell one picture placed five times from
    /// five pictures placed once.
    pub object: lopdf::ObjectId,
    /// The four corners of the transformed unit square, in user space, in the order
    /// `(0,0) (1,0) (1,1) (0,1)`.
    ///
    /// All four rather than a bounding box, because whether the placement is axis-aligned is
    /// decided from them: a rotated image covers a parallelogram, and its bounding box would
    /// claim page area the picture does not cover.
    pub corners: [(f64, f64); 4],
    /// The box around [`Self::corners`], as much of it as the page's rectangular clips and every
    /// form `/BBox` show, in user space; `None` where they show none of it, or where it is drawn
    /// in a layer the default configuration switches off. A clip of another shape is not known to
    /// this reader and does not narrow it (decision #161, PR 58's review).
    pub shown: Option<PathRect>,
}

/// What a page painted, in paint order, for a recognizer to compose into one raster (decision
/// #156): each image a `Do` placed and each rectangle a fill painted, as much of it as the page's
/// clip shows. Or, by name, the first paint of a kind it does not hold — a stroke, a path other
/// than one rectangle, a shading, an inline image, a clip of any other shape, a graphics state that
/// may blend or soften what is painted, a colour this reader does not know — after which nothing
/// more is recorded: a page composed without what it painted could show text no viewer sees.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Composite {
    /// The paints, in paint order.
    pub layers: Vec<CompositeLayer>,
    /// Why the page cannot be composed, where it cannot.
    pub refusal: Option<&'static str>,
}

/// One paint of a [`Composite`], in user space.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CompositeLayer {
    /// The image [`Interpreter::images`] holds at `index`, shown inside `shown`; `fill` is the
    /// colour a stencil mask paints, where it is one set in a device colour space.
    Image {
        index: usize,
        shown: PathRect,
        fill: Option<Fill>,
    },
    /// A rectangle filled in a device colour, as much of it as the clip shows.
    Fill { rect: PathRect, fill: Fill },
}

/// One axis-aligned rectangle a page's path operators drew, in **user space**.
///
/// v1-S1. Captured because a ruled table is a table the document *drew*: the ruling lines are
/// evidence, not an inference about layout. `docs/history/08-V1-SCOPE.md` §5 is why that distinction is
/// worth a slice boundary.
///
/// Held as `f64` here and quantized on the way to the artifact, exactly as a glyph origin is —
/// `docs/01-CONTRACT.md` §4 keeps floats off the wire, not out of the interpreter.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PathRect {
    /// Smaller x, in user space.
    pub x0: f64,
    /// Smaller y.
    pub y0: f64,
    /// Larger x.
    pub x1: f64,
    /// Larger y.
    pub y1: f64,
}

/// One **axis-aligned two-point stroked segment** the page painted, in user space (v1-S8).
///
/// # Not a rectangle, and kept apart from one on purpose
///
/// A `re` or a four-point closed path encloses an area: it is the author saying *this box is
/// here*. A two-point `m`/`l` stroked with `S` is a **line**: the author saying *this edge is
/// here*. `ruled-rects-v1` was built on the first and produces nothing from the second, which is
/// the `stroke-ruled-tables-not-detected` limitation the engine declared from v1-S1 to v1-S7b.
///
/// **It is retired.** v1-S8 shipped `stroke-ruled-v1` and removed the code rather than rewording
/// it, on the rule `assurance.rs` states — a stale limitation is worse than a missing one because
/// a reader acts on it — and `extraction.rs` now asserts its ABSENCE. This sentence said "has
/// declared since v1-S1" until v2-S13.5, written in the very commit that retired it.
///
/// Measured, that limitation costs `cfpb-home-loan-toolkit` 103 of its 159 gold cells: its page 13
/// draws an 8 × 4 loan worksheet as 32 horizontal rules and nothing else. Collapsing a segment
/// into a zero-height `PathRect` would have let the ruled lattice consume it, and a zero-area
/// "cell" is a cell nobody drew — so the two kinds of evidence stay in two fields and a separate
/// rule reads this one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PathSegment {
    /// Smaller x, in user space.
    pub x0: f64,
    /// Smaller y.
    pub y0: f64,
    /// Larger x.
    pub x1: f64,
    /// Larger y.
    pub y1: f64,
    /// Stroked solid in a colour other than white (decision #154): a line a reader sees, which
    /// alone draws a strikeout or an underline. A dash pattern is a guide line's; a fill paints
    /// no line; a white one shows nothing on a white page.
    pub solid: bool,
}

impl PathSegment {
    /// Whether this segment runs left-to-right. A segment is one or the other, never both: a
    /// zero-length one is not captured at all.
    pub fn is_horizontal(self) -> bool {
        approx_eq(self.y0, self.y1)
    }
}

impl PathRect {
    fn from_corners(a: (f64, f64), b: (f64, f64)) -> Self {
        Self {
            x0: a.0.min(b.0),
            y0: a.1.min(b.1),
            x1: a.0.max(b.0),
            y1: a.1.max(b.1),
        }
    }

    /// Whether `other` lies within this rectangle, to a hundredth of a point.
    fn contains(&self, other: &PathRect) -> bool {
        self.x0 <= other.x0 + 0.01
            && self.y0 <= other.y0 + 0.01
            && self.x1 >= other.x1 - 0.01
            && self.y1 >= other.y1 - 0.01
    }

    /// The rectangle as [`crate::latest::Latest`] holds it, `[x0, -x1, y0, -y1]`: it contains a
    /// rectangle where each of these is at most [`Self::contained_bound`] of it, and touches one
    /// where each is at most [`Self::touching_bound`] of it.
    fn as_point(&self) -> [f64; 4] {
        [self.x0, -self.x1, self.y0, -self.y1]
    }

    /// What [`Self::contains`] asks of the rectangle containing this one, as `as_point` holds it.
    fn contained_bound(&self) -> [f64; 4] {
        [
            self.x0 + 0.01,
            -(self.x1 - 0.01),
            self.y0 + 0.01,
            -(self.y1 - 0.01),
        ]
    }

    /// What [`Self::touches`] asks of a rectangle touching this one, as `as_point` holds it.
    fn touching_bound(&self) -> [f64; 4] {
        [self.x1, -self.x0, self.y1, -self.y0]
    }

    /// Whether `other` and this rectangle share any point, edges included (decision #139).
    fn touches(&self, other: &PathRect) -> bool {
        self.x0 <= other.x1 && other.x0 <= self.x1 && self.y0 <= other.y1 && other.y0 <= self.y1
    }

    /// The part of this rectangle `clip` leaves, if any (decision #139).
    fn clip_to(self, clip: Option<PathRect>) -> Option<Self> {
        let Some(c) = clip else {
            return Some(self);
        };
        let r = Self {
            x0: self.x0.max(c.x0),
            y0: self.y0.max(c.y0),
            x1: self.x1.min(c.x1),
            y1: self.y1.min(c.y1),
        };
        (r.x0 <= r.x1 && r.y0 <= r.y1).then_some(r)
    }

    /// The box around the four corners `m` carries the unit square to: where an image lands.
    fn of_unit_square(m: Matrix) -> Self {
        let corners = [
            m.apply(0.0, 0.0),
            m.apply(1.0, 0.0),
            m.apply(1.0, 1.0),
            m.apply(0.0, 1.0),
        ];
        let (xs, ys) = (corners.map(|c| c.0), corners.map(|c| c.1));
        Self {
            x0: xs.iter().copied().fold(f64::INFINITY, f64::min),
            y0: ys.iter().copied().fold(f64::INFINITY, f64::min),
            x1: xs.iter().copied().fold(f64::NEG_INFINITY, f64::max),
            y1: ys.iter().copied().fold(f64::NEG_INFINITY, f64::max),
        }
    }
}

/// What a page painted so far, in paint order, for [`Interpreter::fill_matches_background`] alone
/// (decision #139): each area a fill, a stroke, an image or a shading covered, with its colour where
/// a fill painted it as one rectangle in a device colour, and `None` where what lies there is not
/// compared.
///
/// **Indexed by where it lies**, so a page of a hundred thousand paths does not compare each run
/// with every one of them: an area spanning few cells of the first side in [`BACKDROP_CELLS`] is
/// listed in each, a larger one in each cell of the second side it spans where those are few, and
/// a larger one still in [`Backdrop::wide`]. Lists keep paint order, so the last paint touching a
/// band is the largest index any list holding the band's cells gives — the same answer, in any
/// order of lookup, as reading every paint back to front.
///
/// **The wide, and a band spanning too many cells or a cell listing more than
/// [`BACKDROP_CELL_READ`] paints none of whose last touches it, ask [`crate::latest::Latest`]**
/// (review), where reading them back to front was quadratic in a page's paths: a hundred thousand
/// nested frames, each wide, under a page of runs, or as many dots in one cell.
#[derive(Debug, Default)]
struct Backdrop {
    paints: Vec<(PathRect, Option<Fill>)>,
    cells: [std::collections::BTreeMap<(i64, i64), Vec<usize>>; 2],
    /// The paints too large for either grid, and the number of each.
    wide: (crate::latest::Latest, Vec<usize>),
    /// Every paint.
    all: crate::latest::Latest,
}

/// The sides of the cells of [`Backdrop`]'s two grids, in points.
const BACKDROP_CELLS: [f64; 2] = [32.0, 512.0];

/// How many cells an area may span and still be listed in each.
const BACKDROP_CELLS_MAX: i64 = 64;

/// How many of a cell's paints, the last first, a band reads before it asks every paint.
const BACKDROP_CELL_READ: usize = 64;

impl Backdrop {
    /// The cells of side `side` that `r` spans, `(x0, y0, x1, y1)` inclusive, or `None` where it
    /// spans too many.
    fn cells_of(r: &PathRect, side: f64) -> Option<(i64, i64, i64, i64)> {
        let cell = |v: f64| (v / side).floor().clamp(-1e6, 1e6) as i64;
        let (i0, j0, i1, j1) = (cell(r.x0), cell(r.y0), cell(r.x1), cell(r.y1));
        ((i1 - i0 + 1) * (j1 - j0 + 1) <= BACKDROP_CELLS_MAX).then_some((i0, j0, i1, j1))
    }

    fn push(&mut self, area: PathRect, fill: Option<Fill>) {
        let k = self.paints.len();
        self.paints.push((area, fill));
        self.all.push(area.as_point());
        for (grid, side) in self.cells.iter_mut().zip(BACKDROP_CELLS) {
            if let Some((i0, j0, i1, j1)) = Self::cells_of(&area, side) {
                for i in i0..=i1 {
                    for j in j0..=j1 {
                        grid.entry((i, j)).or_default().push(k);
                    }
                }
                return;
            }
        }
        self.wide.0.push(area.as_point());
        self.wide.1.push(k);
    }

    /// The last paint touching `band`.
    fn last_touching(&mut self, band: &PathRect) -> Option<&(PathRect, Option<Fill>)> {
        let Backdrop {
            paints,
            cells,
            wide,
            all,
        } = self;
        let bound = band.touching_bound();
        let mut last = wide.0.last_at_most(bound).map(|j| wide.1[j]);
        for (grid, side) in cells.iter().zip(BACKDROP_CELLS) {
            let Some((i0, j0, i1, j1)) = Self::cells_of(band, side) else {
                return all.last_at_most(bound).map(|k| &paints[k]);
            };
            for i in i0..=i1 {
                for j in j0..=j1 {
                    let Some(list) = grid.get(&(i, j)) else {
                        continue;
                    };
                    let mut read = list.iter().rev().take(BACKDROP_CELL_READ);
                    let found = read.find(|&&k| paints[k].0.touches(band));
                    if found.is_none() && list.len() > BACKDROP_CELL_READ {
                        return all.last_at_most(bound).map(|k| &paints[k]);
                    }
                    last = last.max(found.copied());
                }
            }
        }
        last.map(|k| &paints[k])
    }
}

/// One axis-aligned rectangle a page **filled**, and the colour it filled it with (decision #42).
///
/// Also in [`Interpreter::rects`], which holds every painted rectangle whatever painted it: this is
/// the same evidence with the one fact a chart's bars are told apart by, kept beside it so the
/// ruled-table rule reads exactly what it read before.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FilledRect {
    /// The rectangle, in user space.
    pub rect: PathRect,
    /// The fill colour in force when it was painted.
    pub fill: Fill,
}

/// One line a page **stroked** (`point-labels-v1`): its points in order, in user space, and the
/// colour it was stroked in.
#[derive(Debug, Clone, PartialEq)]
pub struct Polyline {
    /// Where each segment ends, the first point where the subpath began.
    pub points: Vec<(f64, f64)>,
    /// The stroke colour in force when it was painted.
    pub stroke: Fill,
}

/// One slice of a pie a page **filled** (decision #90): the centre its two straight sides meet at,
/// and the points its arc reaches in order, in user space, with the fill colour in force.
#[derive(Debug, Clone, PartialEq)]
pub struct Wedge {
    /// Where its straight sides meet.
    pub centre: (f64, f64),
    /// Where each piece of its arc ends, in the order drawn, its first where the arc starts.
    pub rim: Vec<(f64, f64)>,
    /// The fill colour in force when it was painted.
    pub fill: Fill,
}

/// A slice of a pie as a subpath draws it (decision #90): its centre, and the points its arc
/// reaches in order, in user space.
type Slice = ((f64, f64), Vec<(f64, f64)>);

/// One open marked-content sequence (v1-S3).
///
/// v0 tracked only the id, which was enough to copy an `/MCID` onto a run and not enough for
/// anything else. Keeping the tag as well is what lets `/Artifact` be told from `/P` — and the
/// alternative to telling them apart is either calling running heads body text or deleting them,
/// the second being an undeclared edit to the document.
///
/// **What a run reads of the whole stack is kept on its top**: whether any open sequence is an
/// artifact and the most hidden layer any opens, each taken from the sequence below as one is
/// opened. A run shown under a deep stack then reads one entry, not every one.
#[derive(Debug, Clone, Copy)]
struct MarkedContent {
    /// Whether this sequence's tag is `/Artifact`, or a sequence it is inside is one.
    artifact: bool,
    /// Its `/MCID`, when the property list was inline and carried one.
    mcid: Option<i64>,
    /// The most hidden of what each `BDC /OC` open here or below makes of the content it opens
    /// (decision #139), `None` where a viewer shows it or no such sequence is optional content.
    layer: Option<crate::layers::Layer>,
}

/// What a form popped of the saved states and the marked-content sequences open where it was
/// drawn, so they are put back where it ends (`docs/30-FORM-XOBJECTS-SCOPE.md` §4) without a copy
/// of either stack at each `Do`: the first `states` and `sequences` entries are still as the form
/// found them, and the ones above those it popped are kept here, the last popped last.
#[derive(Debug, Default)]
struct Floor {
    states: usize,
    popped_states: Vec<(GraphicsState, TextState)>,
    sequences: usize,
    popped_sequences: Vec<MarkedContent>,
}

/// A run drawn in rendering mode 7 whose clip still stands (decision #139).
#[derive(Debug, Clone, Copy)]
struct ClipText {
    /// Its index in [`Interpreter::shown`].
    index: usize,
    /// How many forms were open when it was shown.
    forms: usize,
    /// How many saved states were open when it was shown.
    states: usize,
    /// Its glyphs: from its baseline to seven tenths of its em above, origin to pen end.
    band: PathRect,
}

/// The runs drawn in rendering mode 7 whose clip still stands (decision #139), numbered in the
/// order shown.
///
/// **Indexed by where their glyphs lie** (review), as [`Backdrop`]'s paints are, so a paint or a
/// glyph is compared with the records listed in the cells of [`BACKDROP_CELLS`]'s first side it
/// spans, and with those in `wide`: a page of fifty thousand mode-7 runs no longer compares every
/// later paint and glyph with all of them. A record's band spanning more than
/// [`BACKDROP_CELLS_MAX`] cells is listed in `wide`, and an area spanning more is compared with
/// every record. A list holds the number of a record gone since, passed over and dropped where it
/// is next read.
///
/// **A record read and left standing is counted** (decision #213), since no grid keeps a paint
/// from records crowded where it lies and missed by it: the page pays for them as it pays for its
/// operations ([`crate::budget::CLIP_PASSES_PER_OPERATION`]).
#[derive(Debug, Default)]
struct ClipTexts {
    records: std::collections::BTreeMap<usize, ClipText>,
    /// The number the next record takes.
    next: usize,
    /// The records numbered below this have had their clip take effect at an `ET`.
    armed: usize,
    cells: std::collections::BTreeMap<(i64, i64), Vec<usize>>,
    wide: Vec<usize>,
    /// How many times a standing record was read and left standing, since the page last paid.
    passed: usize,
}

impl ClipTexts {
    fn push(&mut self, c: ClipText) {
        let k = self.next;
        self.next += 1;
        self.records.insert(k, c);
        match Backdrop::cells_of(&c.band, BACKDROP_CELLS[0]) {
            Some((i0, j0, i1, j1)) => {
                for i in i0..=i1 {
                    for j in j0..=j1 {
                        self.cells.entry((i, j)).or_default().push(k);
                    }
                }
            }
            None => self.wide.push(k),
        }
    }

    /// `ET`: every record shown so far takes effect.
    fn arm(&mut self) {
        self.armed = self.next;
    }

    /// Marks as clipping paint each record armed whose glyphs `area` touches, and forgets it.
    fn through(&mut self, area: &PathRect, shown: &mut [ShownText]) {
        let cells = Backdrop::cells_of(area, BACKDROP_CELLS[0]);
        let all: Vec<usize> = match cells {
            Some(_) => Vec::new(),
            None => self.records.keys().copied().collect(),
        };
        let (records, armed, passed) = (&mut self.records, self.armed, &mut self.passed);
        let mut stands = |k: usize| match records.get(&k) {
            Some(c) if k < armed && c.band.touches(area) => {
                if let Some(run) = shown.get_mut(c.index) {
                    run.clips_paint = true;
                }
                records.remove(&k);
                false
            }
            Some(_) => {
                *passed += 1;
                true
            }
            None => false,
        };
        self.wide.retain(|&k| stands(k));
        let Some((i0, j0, i1, j1)) = cells else {
            for k in all {
                stands(k);
            }
            return;
        };
        for i in i0..=i1 {
            for j in j0..=j1 {
                if let Some(list) = self.cells.get_mut(&(i, j)) {
                    list.retain(|&k| stands(k));
                    if list.is_empty() {
                        self.cells.remove(&(i, j));
                    }
                }
            }
        }
    }

    /// Forgets the records shown at more forms, or as many and more saved states, than are open.
    /// Each record is shown at a depth no shallower than any standing before it, since a state is
    /// restored only by `Q` or a form's end, and each forgets those shown deeper: so the records to
    /// forget are the last ones.
    fn prune(&mut self, forms: usize, states: usize) {
        while let Some(last) = self.records.last_entry() {
            let c = last.get();
            if c.forms <= forms && (c.forms < forms || c.states <= states) {
                break;
            }
            last.remove();
        }
    }
}

/// A subpath under construction.
///
/// Tracks only what is needed to decide "is this an axis-aligned rectangle": the points, and
/// whether anything disqualifying happened. A curve or a diagonal disqualifies it permanently —
/// **the alternative is tessellating a Bézier into fake ruling lines**, which would invent a
/// table edge the document never drew.
#[derive(Debug, Default)]
struct Subpath {
    points: Vec<(f64, f64)>,
    disqualified: bool,
    /// Every point the subpath reaches — where a line or a curve ends — for
    /// [`Interpreter::polylines`] (`point-labels-v1`).
    vertices: Vec<(f64, f64)>,
    /// What [`rounded_bar`] reads (decision #88): its curves' control points, how many straight
    /// sides it draws, and whether a line runs on a slant — each measured from where the subpath
    /// stands, a curve's end included.
    controls: Vec<(f64, f64)>,
    sides: u32,
    slanted: bool,
}

/// Interprets one page's content stream.
pub struct Interpreter<'a> {
    fonts: &'a std::collections::BTreeMap<String, std::sync::Arc<Font>>,
    /// The page's `/XObject` resources, by resource name (v1-S6).
    ///
    /// `None` when the caller supplied none, which is not the same as an empty map: an empty map
    /// means the page declares no XObjects, and `None` means nobody looked. A `Do` under `None`
    /// counts as unresolved rather than silently succeeding.
    xobjects: Option<std::collections::BTreeMap<String, lopdf::ObjectId>>,
    gs_stack: Vec<GraphicsState>,
    gs: GraphicsState,
    ts: TextState,
    /// The text state each open `q` saved, beside [`Self::gs_stack`]: the text state is part of
    /// the graphics state (32000-1 §9.3.1), so `Q` restores the font, size, spacing, scaling,
    /// leading, rise and rendering mode as it restores the CTM.
    ts_stack: Vec<TextState>,
    mc_stack: Vec<MarkedContent>,
    /// Runs collected so far.
    pub shown: Vec<ShownText>,
    /// Whether a string has put at least one code on the page since the pen was last placed.
    ///
    /// A `TJ` number moves the pen from where it stands (PDF 32000-1 §9.4.3), so it opens a gap
    /// after text only when text was drawn since. `BT`, `Td`, `TD`, `T*`, `Tm`, the line move of
    /// `'` and `"`, and a `cm` or `Q` that changes the CTM place the pen and clear this. Every
    /// string with codes sets it, including a run later dropped for an undecodable code.
    ///
    /// A dropped run is not in [`Self::shown`], and since 2026-09-18 its pen travels over every
    /// one of its codes anyway, so a later run in the same text object sits where the document
    /// draws it. The gap after it is written onto the last run kept, as before, because
    /// suppressing it would fuse two words across text the reader lost.
    text_drawn_since_placement: bool,
    /// The first code the decoder could not map, as a typed diagnostic rather than a silent drop.
    /// The first alone, the one read: a page of dropped runs keeps no message for each (decision
    /// #211).
    pub undecodable: Option<String>,
    /// Axis-aligned rectangles this page painted, in user space (v1-S1).
    ///
    /// Only **painted** subpaths land here. A path built and then discarded with `n`, or used
    /// solely as a clip, drew no ink and is not a ruling line. Since `ruled-rects-v14` (decision
    /// #113) also the rules a fill painted as polygons, each as the rectangle it outlines
    /// ([`outlined_rules`]), and in no other field.
    pub rects: Vec<PathRect>,
    /// The rectangles a fill painted, each with its fill colour (decision #42). A rectangle only
    /// stroked is not here: an outline is not a bar. A form's filled rectangles are kept, where
    /// [`Interpreter::rects`] drops a form's ink: a chart is often drawn as a form, and its bars are
    /// not the page furniture the ruled rule keeps out. A fill whose middle the page clips away is
    /// not here (decision #105).
    pub filled: Vec<FilledRect>,
    /// The rectangles a fill painted with a corner named twice in a row (`bar-labels-v2`): a
    /// producer's rounded corner of radius nought draws a bar so. Kept apart from
    /// [`Interpreter::filled`], which the ruled rule's padding test reads, so every other rule
    /// reads exactly what it read before; the chart rule reads both.
    pub filled_repeated: Vec<FilledRect>,
    /// The bars a fill painted with their ends or corners rounded (decision #88): each the box of
    /// a subpath [`rounded_bar`] reads. Kept apart from [`Interpreter::filled`], as
    /// [`Interpreter::filled_repeated`] is, for the chart rule alone.
    pub filled_rounded: Vec<FilledRect>,
    /// The bars straight lines a stroke painted draw (decision #105): each line run along an axis,
    /// stroked solid [`STROKE_BAR_MIN`] wide or more, as the box its stroke covers — a round or
    /// square cap half a width past each end — in the stroke colour, and whether its cap is round.
    /// For the chart rules alone.
    pub stroked: Vec<(FilledRect, bool)>,
    /// The rectangles a fill alone painted white (`ruled-rects-v10`), also in
    /// [`Interpreter::rects`]. On white paper they draw no line a reader sees, so a grid's merged
    /// cells are never read from their edges. Dropped with a form's ink, as `rects` is.
    pub white: Vec<PathRect>,
    /// The rectangles a stroke outlined white or dashed, over no fill or a white one (decision
    /// #154, review), also in [`Interpreter::rects`]: no line a reader sees, so no strikeout or
    /// underline is read from them.
    pub faint: Vec<PathRect>,
    /// The rectangles a fill alone painted over paint of their own colour (`ruled-rects-v12`) —
    /// the last fill beneath that contains them, which since decision #105 the page does not clip
    /// away — also in [`Interpreter::rects`]: a cell's padding
    /// painted over its background, whose edges no reader sees and whose area the fill beneath
    /// already covers. Dropped with a form's ink, as `rects` is.
    pub inset: Vec<PathRect>,
    /// The rectangles a fill alone painted, each with its colour (`ruled-rects-v13`, decision
    /// #100), also in [`Interpreter::rects`]: no stroke drew their edges, so where two of one
    /// colour abut, the edge they share is no line a reader sees. Dropped with a form's ink, as
    /// `rects` is.
    pub filled_alone: Vec<FilledRect>,
    /// The box of every path a fill or a stroke painted, in user space, curves included and a
    /// form's paths kept (`figure-regions-v1`, decision #46) — the figure rule's only input. A
    /// path ended with `n` painted nothing and is not here. Beside each box, since decision #95,
    /// whether the path drew more than rectangles and axis-aligned lines — a curve, a slant, a
    /// polygon — as an icon's outline does and a panel or a rule does not.
    pub painted: Vec<(PathRect, bool)>,
    /// The lines a stroke painted (`point-labels-v1`): each subpath's points in order — where a
    /// curve ends, not its control points — in user space, with the stroke colour in force. A line
    /// chart's series are such lines, and a legend's short strokes name them. Read by the line
    /// rule alone.
    pub polylines: Vec<Polyline>,
    /// The small marks a fill painted (`point-labels-v1`): the box of each filled path a point to
    /// fifteen points each way and near square — a dot, a diamond, a triangle, a small square —
    /// with its fill colour. A line chart sets its points so, and a legend its swatches. Read by
    /// the line rule alone.
    pub marks: Vec<FilledRect>,
    /// The slices a fill painted (`slice-labels-v1`, decision #90): each subpath [`wedge`] reads,
    /// with its fill colour. Read by the pie rule alone.
    pub wedges: Vec<Wedge>,
    /// What was painted on the page so far, in paint order, for
    /// [`Self::fill_matches_background`] alone (decision #139): each area a fill, a wide stroke,
    /// an image or a shading covered, with its colour where a fill painted it as one rectangle in
    /// a device colour, and `None` where what lies there is not compared. A form's paint is kept.
    backdrop: Backdrop,
    /// [`Self::filled`] as [`crate::latest::Latest`] holds it, so a fill finds the last fill
    /// containing it without reading every earlier one.
    filled_index: crate::latest::Latest,
    /// The names the page's `/Properties` give content a viewer does not show (decision #139).
    layers: std::collections::BTreeMap<Vec<u8>, crate::layers::Layer>,
    /// Runs drawn in rendering mode 7 whose clip still stands (decision #139): each one's index in
    /// [`Self::shown`], how many forms and saved states were open when it was shown, its glyph
    /// band, and whether `ET` has made its clip take effect, indexed by where it lies.
    clip_text: ClipTexts,
    /// The names the page's `/ExtGState` gives graphics states that change no fill's colour
    /// (decision #139): no blend mode but `/Normal` or `/Compatible`, no soft mask, no fill alpha
    /// under one.
    plain_states: std::collections::BTreeSet<Vec<u8>>,
    /// The names the page's `/ColorSpace` gives spaces whose components read as a device colour's,
    /// each with how many it has (decision #156).
    colour_spaces: std::collections::BTreeMap<Vec<u8>, u8>,
    /// How many subpaths of the path being built drew a line (decision #139), so a stroke can tell
    /// a path of rectangles and axis-aligned lines from one with any other subpath.
    path_subpaths: usize,
    /// The box of the path being built: every point and control point it has named so far.
    path_box: Option<PathRect>,
    /// Whether a subpath of the path being built drew more than a rectangle or an axis-aligned
    /// line (decision #95), read as each subpath ends.
    path_shaped: bool,
    /// Whether a subpath read as a rectangle names its corners without walking its edges — `m l l
    /// l` doubling back on one edge encloses nothing (decision #156, review). Only composition and
    /// the clip read it; table detection reads such a path as before.
    path_unwalked: bool,
    /// Axis-aligned two-point stroked segments this page painted, in user space (v1-S8).
    ///
    /// Only **painted** ones, exactly as for [`Interpreter::rects`]: a path ended with `n` or used
    /// as a clip drew no ink and is not a ruling line.
    pub segments: Vec<PathSegment>,
    /// The subpath being built.
    subpath: Subpath,
    /// Rectangles from the current path, pending a painting operator.
    pending: Vec<PathRect>,
    /// Rectangles from the current path drawn with a corner named twice in a row, pending a fill:
    /// for [`Interpreter::filled_repeated`] alone (`bar-labels-v2`).
    pending_filled: Vec<PathRect>,
    /// Rounded bars from the current path, pending a fill: for [`Interpreter::filled_rounded`]
    /// alone (decision #88).
    pending_rounded: Vec<PathRect>,
    /// Rules the current path outlines as polygons, pending a fill: for [`Interpreter::rects`]
    /// alone (decision #113).
    pending_rules: Vec<PathRect>,
    /// Slices from the current path, pending a fill: for [`Interpreter::wedges`] alone (decision
    /// #90).
    pending_wedges: Vec<Slice>,
    /// Segments from the current path, pending a painting operator (v1-S8).
    pending_segments: Vec<PathSegment>,
    /// The current path's subpaths as lines, pending a painting operator (`point-labels-v1`).
    pending_polylines: Vec<Vec<(f64, f64)>>,
    /// How many runs were dropped because a font could not map one of their codes.
    ///
    /// Separate from [`Interpreter::undecodable`]'s length: one run can carry several
    /// unmappable codes, and what a caller needs to know is how many pieces of text are
    /// **missing from the artifact**, not how many diagnostics were produced.
    pub dropped_runs: u32,
    /// How many runs held a code their font's declared map left unmapped and the font itself
    /// stated (decision #43, [`crate::font_fallback`]). Kept, and counted so the artifact says so.
    pub fallback_runs: u32,
    /// How many `BDC` sequences supplied their property list **by name** (v1-S3).
    ///
    /// Those may carry an `/MCID` this profile did not resolve, so their content can look
    /// untagged when it is not. Counted rather than assumed away.
    pub props_by_name: u32,
    /// How many `BDC` sequences carry `/ActualText`, `/Alt` or `/E` in an inline property list
    /// (review 2026-09-26).
    ///
    /// Each is the document's own text for what it marks, which this profile does not read: a run
    /// is the glyphs the page draws. Counted so the artifact can say so.
    pub alternate_texts: u32,
    /// Runs whose string ends part-way through a character code, the lone last byte read as a
    /// code of its own (review 2026-09-26; [`crate::fonts::Font::split_codes`]).
    pub partial_code_runs: u32,
    /// Image XObjects this page painted, in the order it painted them (v1-S6).
    pub images: Vec<ImagePlacement>,
    /// `Do` calls naming an XObject this profile could not resolve (v1-S6).
    ///
    /// A name absent from `/Resources /XObject`, or a resource that is not a stream. Counted and
    /// declared rather than refused: a `Do` whose name does not resolve drew nothing this reader
    /// can describe, and rejecting the whole document over it would turn files that parse today
    /// into failures. Counted rather than ignored, because "no image nodes" must not be able to
    /// mean "there were images and the reader lost them".
    pub unresolved_xobjects: u32,
    /// Inline images (`BI`/`ID`/`EI`) this page drew (v1-S6).
    ///
    /// Not emitted as nodes: an inline image has no object number to address and no independent
    /// stream to digest, because its samples live in the content stream itself. Counted so the
    /// absence of a node for it is visible on the artifact.
    pub inline_images: u32,
    /// Text-showing operators run on this page, a form's each time the page draws it — what
    /// `classify` counts as `text_operators`, and the half of its `scanned` reason the OCR trigger
    /// reads (`docs/35-OCR-SCOPE.md` §4). Counted before the operands are read, so a string this
    /// reader cannot decode still counts: the page has a text layer, whatever it says.
    pub text_operators: u32,
    /// What the page painted, for a recognizer to compose (decision #156).
    pub composite: Composite,
    /// The index of the operation [`Self::run_inner`] is dispatching, recorded before every
    /// dispatch and read by [`Self::show`] (auto-tagging S2).
    ///
    /// On the interpreter rather than threaded through `dispatch` as an argument, because the
    /// four text-showing arms reach `show` through two helpers and the index is a fact about the
    /// loop, not about any operand.
    op_index: usize,
    /// Resolves the object a `Do` names to the form it draws (`docs/30-FORM-XOBJECTS-SCOPE.md`).
    /// `None` when the caller supplied none, and then no form is entered.
    forms: Option<&'a FormResolver<'a>>,
    /// The forms being drawn, innermost last: each one's object id, the form, and the resource path
    /// its fonts are named by (`Xf1`, then `Xf1/Xf2`).
    form_stack: Vec<(lopdf::ObjectId, Arc<Form>, String)>,
    /// What each form in [`Self::form_stack`] popped of the stacks it found, beside it.
    floors: Vec<Floor>,
    /// Operations forms and shown text may still cost on this page: what is left of the page's
    /// allowance.
    ops_left: usize,
    /// Whether a form or shown text passed that allowance, so the page is read again alone or
    /// refused.
    pub(crate) ops_exhausted: bool,
    /// What forms and shown text cost on this page, a form drawn twice counted twice, for the
    /// document's budget.
    pub(crate) ops_run: usize,
    /// Bytes of text this page has shown, its strings, what they decode to past them, the font
    /// names their runs carry, and a byte for each space a `TJ` writes
    /// ([`crate::budget::SHOWN_BYTES_PER_OPERATION`]).
    shown_bytes: usize,
    /// How many times a rendering-mode-7 run still standing was read and left by what the page
    /// painted and showed ([`crate::budget::CLIP_PASSES_PER_OPERATION`], decision #213).
    clip_passed: usize,
    /// The document's budget, charged for the text this page keeps as it is shown (decision #211).
    kept: Option<&'a crate::budget::ContentBudget>,
    /// What a reading of this page dropped to be read again alone was charged for its text, which
    /// this one is not charged again ([`crate::budget::ContentBudget::take_kept`]).
    kept_credit: usize,
    /// Bytes of codes, text and font names the runs this page keeps carry
    /// ([`crate::budget::KEPT_BYTES_PER_RUN`]).
    kept_bytes: usize,
    /// What this page keeps and has not yet settled with the budget ([`crate::budget::KEPT_CHUNK`]).
    kept_owed: usize,
    /// What this page keeps, as far as it has settled with the budget, its credit included.
    pub(crate) kept_settled: usize,
    /// `/MCID`s on marked-content sequences opened inside a form, which bind nothing (§7).
    pub(crate) form_mcids: u32,
    /// The index in [`Self::shown`] of the last run this content stream showed: the page's, or the
    /// form's being drawn. A `TJ` gap is written onto it and never onto a run another stream showed
    /// (`docs/30-FORM-XOBJECTS-SCOPE.md`): a form's dropped run would otherwise lend its gaps to the
    /// page's last run, and on the page it is `shown.last()` exactly as before forms were entered.
    last_run: Option<usize>,
    /// How many characters a run's text holds — its index in [`Self::shown`], its text's length in
    /// bytes, its characters — where a `TJ` gap last wrote a space onto it: the index the next
    /// gap's space takes, without counting the run again for each number in the array.
    last_run_chars: Option<(usize, usize, usize)>,
}

impl<'a> Interpreter<'a> {
    /// Start an interpreter over a page's fonts.
    pub fn new(fonts: &'a std::collections::BTreeMap<String, std::sync::Arc<Font>>) -> Self {
        Self {
            fonts,
            gs_stack: Vec::new(),
            gs: GraphicsState::default(),
            ts: TextState::default(),
            ts_stack: Vec::new(),
            mc_stack: Vec::new(),
            shown: Vec::new(),
            text_drawn_since_placement: false,
            undecodable: None,
            rects: Vec::new(),
            white: Vec::new(),
            faint: Vec::new(),
            filled_alone: Vec::new(),
            inset: Vec::new(),
            painted: Vec::new(),
            polylines: Vec::new(),
            marks: Vec::new(),
            wedges: Vec::new(),
            backdrop: Backdrop::default(),
            filled_index: crate::latest::Latest::default(),
            layers: std::collections::BTreeMap::new(),
            clip_text: ClipTexts::default(),
            plain_states: std::collections::BTreeSet::new(),
            colour_spaces: std::collections::BTreeMap::new(),
            path_subpaths: 0,
            path_box: None,
            path_shaped: false,
            path_unwalked: false,
            filled: Vec::new(),
            filled_repeated: Vec::new(),
            filled_rounded: Vec::new(),
            stroked: Vec::new(),
            segments: Vec::new(),
            subpath: Subpath::default(),
            pending: Vec::new(),
            pending_filled: Vec::new(),
            pending_rounded: Vec::new(),
            pending_rules: Vec::new(),
            pending_wedges: Vec::new(),
            pending_segments: Vec::new(),
            pending_polylines: Vec::new(),
            dropped_runs: 0,
            fallback_runs: 0,
            props_by_name: 0,
            alternate_texts: 0,
            partial_code_runs: 0,
            images: Vec::new(),
            unresolved_xobjects: 0,
            inline_images: 0,
            text_operators: 0,
            composite: Composite::default(),
            xobjects: None,
            op_index: 0,
            forms: None,
            form_stack: Vec::new(),
            floors: Vec::new(),
            // A caller that supplies no allowance ([`Self::with_forms`]) has the page ceiling.
            ops_left: crate::budget::MAX_PAGE_OPERATIONS,
            ops_exhausted: false,
            ops_run: 0,
            shown_bytes: 0,
            clip_passed: 0,
            kept: None,
            kept_credit: 0,
            kept_bytes: 0,
            kept_owed: 0,
            kept_settled: 0,
            form_mcids: 0,
            last_run: None,
            last_run_chars: None,
        }
    }

    /// Supply the page's `/XObject` resource dictionary, so `Do` can be resolved (v1-S6).
    ///
    /// Separate from [`Self::new`] because a caller that has no resources — every unit test in
    /// this module — must still be able to build an interpreter, and because it makes the
    /// dependency visible at the one call site that has a document to hand.
    pub fn with_xobjects(
        mut self,
        xobjects: std::collections::BTreeMap<String, lopdf::ObjectId>,
    ) -> Self {
        self.xobjects = Some(xobjects);
        self
    }

    /// Supply the names the page's `/Properties` give content a viewer does not show (decision
    /// #139). Without them a `BDC /OC` on the page hides nothing.
    pub(crate) fn with_layers(
        mut self,
        layers: std::collections::BTreeMap<Vec<u8>, crate::layers::Layer>,
    ) -> Self {
        self.layers = layers;
        self
    }

    /// Supply the names the page's `/ExtGState` gives graphics states that change no fill's colour
    /// (decision #139). Without them text drawn under any `gs` is not compared with what lies
    /// beneath it.
    pub(crate) fn with_plain_states(mut self, names: std::collections::BTreeSet<Vec<u8>>) -> Self {
        self.plain_states = names;
        self
    }

    /// Supply the names the page's `/ColorSpace` gives spaces whose components read as a device
    /// colour's (decision #156). Without them a colour set in a named space is not known.
    pub(crate) fn with_colour_spaces(
        mut self,
        names: std::collections::BTreeMap<Vec<u8>, u8>,
    ) -> Self {
        self.colour_spaces = names;
        self
    }

    /// Supply what resolves the forms a page draws, and how many operations they and the text the
    /// page shows may cost between them (`docs/30-FORM-XOBJECTS-SCOPE.md` §5; decision #211).
    /// Without it no form is entered.
    pub(crate) fn with_forms(mut self, forms: &'a FormResolver<'a>, ops_left: usize) -> Self {
        self.forms = Some(forms);
        self.ops_left = ops_left;
        self
    }

    /// Charge the text this page keeps to `budget`, the document's, as it is shown, past the
    /// `credit` an earlier reading of the page was charged (decision #211). Without it nothing is
    /// charged.
    pub(crate) fn with_kept(
        mut self,
        budget: &'a crate::budget::ContentBudget,
        credit: usize,
    ) -> Self {
        self.kept = Some(budget);
        self.kept_credit = credit;
        self
    }

    /// The `/MCID` of the **innermost** open sequence.
    ///
    /// Innermost rather than nearest-enclosing-with-an-id, which is the v0 behaviour preserved
    /// verbatim. A nested sequence that declares no id is its own content item, and reaching past
    /// it to borrow an ancestor's id would file this text under a structure element that does not
    /// claim it.
    fn current_mcid(&self) -> Option<i64> {
        self.mc_stack.last().and_then(|m| m.mcid)
    }

    /// Whether any open sequence is an `/Artifact`.
    ///
    /// The whole stack: artifact content stays artifact content however deeply it is nested. The
    /// innermost sequence holds the answer ([`MarkedContent`]).
    fn inside_artifact(&self) -> bool {
        self.mc_stack.last().is_some_and(|m| m.artifact)
    }

    /// What the open optional content makes of a run shown now (decision #139): hidden where any
    /// enclosing `BDC /OC` or form is switched off; else not evaluated where one is a membership
    /// dictionary. The innermost sequence holds the sequences' answer ([`MarkedContent`]).
    fn layer(&self) -> Option<crate::layers::Layer> {
        let forms = self.form_stack.iter().filter_map(|(_, form, _)| form.layer);
        self.mc_stack
            .last()
            .and_then(|m| m.layer)
            .into_iter()
            .chain(forms)
            .max()
    }

    /// Open a marked-content sequence, taking what the stack below holds ([`MarkedContent`]).
    fn open_sequence(
        &mut self,
        artifact: bool,
        mcid: Option<i64>,
        layer: Option<crate::layers::Layer>,
    ) {
        let below = self.mc_stack.last();
        self.mc_stack.push(MarkedContent {
            artifact: artifact || below.is_some_and(|m| m.artifact),
            mcid,
            layer: layer.max(below.and_then(|m| m.layer)),
        });
    }

    /// Whether a run on `band` is filled in the colour of what lies beneath it (decision #139).
    ///
    /// `band` is the run's glyphs: from its baseline to seven tenths of its em above, from its
    /// origin to where its pen ends, in user space. Beneath it is the last paint in
    /// [`Self::backdrop`] that touches it. Matched where that paint is one rectangle filled in a
    /// device colour under no `gs`, covers the whole band, and is the run's fill — the same
    /// operands in the same space, or both exactly white — and where nothing was painted there at
    /// all and the run is exactly white, the page's own colour. Any other paint beneath, a fill
    /// not set in a device space, or a `gs` that may blend or mask the run itself matches nothing.
    /// Only a run that is filled and not stroked (`Tr 0` or `4`) is compared.
    fn fill_matches_background(&mut self, band: PathRect) -> bool {
        let fill = self.gs.fill;
        if !matches!(self.ts.render_mode, 0 | 4) || !self.gs.fill_device || self.gs.text_blends {
            return false;
        }
        match self.backdrop.last_touching(&band) {
            None => fill.is_exactly_white(),
            Some((area, Some(beneath))) if area.contains(&band) => {
                beneath.same(fill) || (beneath.is_exactly_white() && fill.is_exactly_white())
            }
            Some(_) => false,
        }
    }

    /// Records that `area` was painted over (decision #139), in `fill` where that is a colour
    /// [`Self::fill_matches_background`] compares: as much of it as the page's known clip shows.
    ///
    /// Paint in a layer switched off is not drawn, and is not recorded. Under a clip whose shape is
    /// not one rectangle the paint is recorded at its full extent, in no colour. Every paint shows
    /// the rendering-mode-7 runs whose clip it is drawn through.
    fn paint(&mut self, area: PathRect, fill: Option<Fill>) {
        let fill = match self.layer() {
            Some(crate::layers::Layer::Off) => return,
            Some(crate::layers::Layer::NotEvaluated) => None,
            None if self.gs.clip_unknown => None,
            None => fill,
        };
        if let Some(shown) = self.shown_part(area) {
            self.through_clip_text(&shown);
            self.backdrop.push(shown, fill);
        }
    }

    /// As much of `area` as the page's known clip and each open form's `/BBox` show, or `None`
    /// where they show none of it.
    fn shown_part(&self, area: PathRect) -> Option<PathRect> {
        area.clip_to(self.gs.clip)
            .and_then(|a| a.clip_to(self.gs.form_clip))
    }

    /// Decision #156: the page cannot be composed, for `why`, the first reason kept.
    fn uncomposable(&mut self, why: &'static str) {
        self.composite.refusal.get_or_insert(why);
    }

    /// Decision #156: whether paint drawn now may still go into [`Self::composite`] — `false` once
    /// it is refused — and refused where it is drawn under a state the composition does not hold.
    /// `Ok(false)` is paint a viewer does not show, in a layer switched off. Text the page shows
    /// does not end it (decision #161): a scan carrying a few drawn words is composed as one
    /// carrying none, the drawn words left out of the raster, where they are runs already.
    fn composable(&mut self) -> Option<bool> {
        if self.composite.refusal.is_some() {
            return None;
        }
        let why = match self.layer() {
            Some(crate::layers::Layer::Off) => return Some(false),
            Some(crate::layers::Layer::NotEvaluated) => "layer-not-read",
            None if self.gs.clip_unknown => "clip-not-rectangular",
            None if self.gs.text_blends => "graphics-state-not-read",
            None => return Some(true),
        };
        self.uncomposable(why);
        None
    }

    /// Decision #156: whether the fill colour is one a composition paints — set in a space whose
    /// components read as a device colour's, with as many operands as that space has components (a
    /// viewer reads the last of more, review).
    fn fill_composable(&self) -> bool {
        self.gs.fill_space != 0 && self.gs.fill.count == self.gs.fill_space
    }

    /// Decision #156: the fill a composition paints in — the colour set, where
    /// [`Self::fill_composable`], or, where `cs` named a space and no colour was set in it since,
    /// that space's initial colour: black, `0 0 0 1` in CMYK (second review: `/DeviceRGB cs` and a
    /// stencil was refused, though a viewer paints it black).
    fn composite_fill(&self) -> Option<crate::text_state::Fill> {
        if self.fill_composable() {
            return Some(self.gs.fill);
        }
        let space = self.gs.fill_space;
        (self.gs.fill_initial && space != 0).then(|| {
            let mut components = [0; 4];
            if space == 4 {
                components[3] = 1000;
            }
            crate::text_state::Fill {
                components,
                count: space,
            }
        })
    }

    /// Decision #156: the image [`Self::images`] holds at `index`, placed over `area`.
    fn compose_image(&mut self, index: usize, area: PathRect) {
        if self.composable() != Some(true) {
            return;
        }
        let fill = self.composite_fill();
        if let Some(shown) = self.shown_part(area) {
            self.composite
                .layers
                .push(CompositeLayer::Image { index, shown, fill });
        }
    }

    /// Decision #156: the path a painting operator just ended — one rectangle filled in a device
    /// colour, or anything else, which refuses the page.
    fn compose_path(&mut self, strokes: bool, fills: bool, shaped: bool, subpaths: usize) {
        if self.composable() != Some(true) {
            return;
        }
        if strokes {
            return self.uncomposable("stroke");
        }
        let (true, [rect], false, 1) = (fills, &self.pending[..], shaped, subpaths) else {
            return self.uncomposable("path-not-rectangular");
        };
        let Some(fill) = self.composite_fill() else {
            return self.uncomposable("fill-colour-not-read");
        };
        if let Some(rect) = self.shown_part(*rect) {
            self.composite
                .layers
                .push(CompositeLayer::Fill { rect, fill });
        }
    }

    /// Marks as clipping paint each rendering-mode-7 run whose clip has taken effect, still stands,
    /// and whose glyphs `area` touches (decision #139), as much of `area` as the text clips in
    /// force leave.
    fn through_clip_text(&mut self, area: &PathRect) {
        if let Some(area) = area.clip_to(self.gs.text_clip) {
            self.clip_text.through(&area, &mut self.shown);
        }
    }

    /// Forgets the rendering-mode-7 runs whose clip the state just restored took away.
    fn prune_clip_text(&mut self) {
        let (forms, states) = (self.form_stack.len(), self.gs_stack.len());
        self.clip_text.prune(forms, states);
    }

    /// Interpret a decoded content stream.
    ///
    /// # Errors
    ///
    /// - [`EngineError::Unsupported`] — a token that is not in PDF 32000-1 Table A.1. **This is
    ///   the fail-closed rule**: an unrecognised operator stops the parse rather than being
    ///   skipped, because a skipped operator can silently move or delete text.
    /// - [`EngineError::Malformed`] — an operator whose operands are the wrong shape.
    pub fn run(&mut self, ops: &[lopdf::content::Operation]) -> Result<(), EngineError> {
        match self.run_inner(ops) {
            Ok(()) => Ok(()),
            Err(e) => {
                // **Fail closed means the partial output goes too.** Through M6 this method
                // returned `Err` and left everything shown before the bad operator sitting in
                // `self.shown`. Nothing read it — `extract` propagates with `?` and drops the
                // interpreter — so no artifact was ever wrong. But the guarantee was the call
                // site's, not the type's, and the test that was supposed to cover it passed
                // only because it never showed text before the refusal (M7 triage).
                //
                // Discarding here makes it the type's guarantee: there is no state a later
                // caller could read and mistake for a complete parse of a document this
                // interpreter refused.
                self.shown.clear();
                self.undecodable = None;
                self.rects.clear();
                self.white.clear();
                self.inset.clear();
                self.filled_alone.clear();
                self.segments.clear();
                self.pending.clear();
                self.pending_filled.clear();
                self.pending_rounded.clear();
                self.pending_rules.clear();
                self.pending_wedges.clear();
                self.pending_polylines.clear();
                self.polylines.clear();
                self.marks.clear();
                self.wedges.clear();
                self.backdrop = Backdrop::default();
                self.clip_text = ClipTexts::default();
                self.subpath = Subpath::default();
                self.dropped_runs = 0;
                Err(e)
            }
        }
    }

    fn run_inner(&mut self, ops: &[lopdf::content::Operation]) -> Result<(), EngineError> {
        for (index, op) in ops.iter().enumerate() {
            self.op_index = index;
            self.step(op)?;
        }
        self.settle()
    }

    /// One operation: refused outside Table A.1 or given too many operands, dispatched otherwise.
    fn step(&mut self, op: &lopdf::content::Operation) -> Result<(), EngineError> {
        let token = op.operator.as_str();
        let operator = Operator::of(token)?;
        // Too few is refused where an operand is read; too many only here, because reading
        // the first of them is where this reader and a renderer part (review 2026-09-26).
        if let Some(n) = operator.operands_read().filter(|&n| op.operands.len() > n) {
            return Err(EngineError::Malformed {
                what: "content stream".into(),
                detail: format!(
                    "`{token}` takes {n} operand(s) in PDF 32000-1 Table A.1 and was given {}: \
                     a renderer reads the last {n} and this reader the first, so it refuses \
                     rather than place text where no renderer draws it",
                    op.operands.len()
                ),
            });
        }
        self.dispatch(operator, &op.operands)?;
        self.charge_clip_passes()
    }

    /// Whether a point lies outside the rectangle the page clips to by more than [`CLIP_SLACK`]
    /// (decision #105).
    fn outside_clip(&self, (x, y): (f64, f64)) -> bool {
        self.gs.clip.is_some_and(|c| {
            x < c.x0 - CLIP_SLACK
                || x > c.x1 + CLIP_SLACK
                || y < c.y0 - CLIP_SLACK
                || y > c.y1 + CLIP_SLACK
        })
    }

    /// Whether the current CTM maps axis-aligned rectangles to axis-aligned rectangles.
    ///
    /// True for scale-and-translate (and axis-swapping 90° rotations). False for any skew or
    /// off-axis rotation, where a rectangle's image is a parallelogram and its bounding box would
    /// be four edges the document did not draw.
    fn ctm_is_axis_aligned(&self) -> bool {
        let m = self.gs.ctm;
        (approx_eq(m.b, 0.0) && approx_eq(m.c, 0.0)) || (approx_eq(m.a, 0.0) && approx_eq(m.d, 0.0))
    }

    /// Widen the box of the path being built to hold `p`, a point in user space.
    fn grow_path_box(&mut self, p: (f64, f64)) {
        let b = self.path_box.get_or_insert(PathRect {
            x0: p.0,
            y0: p.1,
            x1: p.0,
            y1: p.1,
        });
        b.x0 = b.x0.min(p.0);
        b.y0 = b.y0.min(p.1);
        b.x1 = b.x1.max(p.0);
        b.y1 = b.y1.max(p.1);
    }

    /// Turn the subpath under construction into a rectangle, if it is one.
    ///
    /// A rectangle is four or five points (the fifth closing back to the first), all segments
    /// axis-aligned, spanning exactly two distinct x values and two distinct y values. Anything
    /// else — an L, a triangle, a polyline, a curve — is discarded rather than approximated.
    /// Decision #95: notes where `sub` draws more than a rectangle or an axis-aligned line — a
    /// curve or a slant (what disqualifies it as a ruling line), or a polygon — for
    /// [`Interpreter::painted`]. Its points are in page space already, so a rotated CTM reads
    /// here as what it draws.
    fn note_shape(&mut self, sub: &Subpath) {
        if sub.disqualified {
            self.path_shaped = true;
        } else if sub.points.len() >= 2 {
            let pts = &sub.points;
            let (a, b) = (pts[0], pts[pts.len() - 1]);
            let line = pts.len() == 2 && (approx_eq(a.0, b.0) || approx_eq(a.1, b.1));
            let boxed = rectangle(pts).is_some() || rectangle(&once_each(pts)).is_some();
            self.path_shaped |= !(line || boxed);
        }
    }

    fn flush_subpath(&mut self) {
        let sub = std::mem::take(&mut self.subpath);
        self.note_shape(&sub);
        if sub.points.len() >= 2 {
            self.path_subpaths += 1;
        }
        if sub.vertices.len() >= 2 {
            self.pending_polylines.push(sub.vertices.clone());
        }
        if self.ctm_is_axis_aligned() {
            self.pending_rounded.extend(rounded_bar(&sub));
        }
        self.pending_wedges.extend(wedge(&sub));
        if !self.ctm_is_axis_aligned() {
            return;
        }
        if sub.disqualified {
            // Decision #113: slants and no curve may outline a rule, which a fill then paints.
            if sub.controls.is_empty() {
                self.pending_rules.extend(outlined_rules(&sub.points));
            }
            return;
        }
        let pts = &sub.points;
        // v1-S8. A two-point axis-aligned run is a ruling LINE, not a box. Captured separately —
        // see `PathSegment`. A zero-length one is a `m`/`l` pair that moved nowhere and drew no
        // edge, so it is not evidence of anything and is dropped.
        if pts.len() == 2 {
            let (a, b) = (pts[0], pts[1]);
            let horizontal = approx_eq(a.1, b.1) && !approx_eq(a.0, b.0);
            let vertical = approx_eq(a.0, b.0) && !approx_eq(a.1, b.1);
            if horizontal || vertical {
                self.pending_segments.push(PathSegment {
                    x0: a.0.min(b.0),
                    y0: a.1.min(b.1),
                    x1: a.0.max(b.0),
                    y1: a.1.max(b.1),
                    solid: false,
                });
            }
            return;
        }
        if let Some(rect) = rectangle(pts) {
            self.pending.push(rect);
            self.path_unwalked |= !walks_rectangle(pts);
        } else if let Some(rect) = rectangle(&once_each(pts)) {
            // `bar-labels-v2`: every corner named twice — a rounded corner of radius nought — still
            // draws the rectangle, and a fill makes it a bar. Only the chart rule reads it.
            self.pending_filled.push(rect);
        }
    }

    /// The exhaustive match. **No wildcard arm.**
    fn dispatch(&mut self, op: Operator, operands: &[lopdf::Object]) -> Result<(), EngineError> {
        use Operator::*;
        match op {
            // --- graphics state: affects glyph placement through the CTM ---
            SaveState => {
                self.gs_stack.push(self.gs);
                self.ts_stack.push(self.ts.clone());
            }
            RestoreState => {
                let popped = self.gs_stack.pop();
                let restored = popped.unwrap_or_default();
                // Decision #139: a clip a mode-7 run set ends with the state that held it.
                self.prune_clip_text();
                // A CTM change moves where the next glyph lands (§9.4.4), so it places the pen.
                // Exact comparison: an epsilon would be a threshold, and NaN compares unequal.
                if restored.ctm != self.gs.ctm {
                    self.text_drawn_since_placement = false;
                }
                self.gs = restored;
                // The text state `q` saved, without the text and line matrices: those belong to
                // the text object, not the graphics state. Until 2026-10-05 `Q` left the text
                // state as it stood, so a font a producer set inside `q … Q` for one space went
                // on decoding every string after it — through that font's `ToUnicode`, which
                // maps none of their codes — and the runs were omitted as undecodable. An
                // unbalanced `Q` leaves the text state as it is.
                if let Some(saved) = self.ts_stack.pop() {
                    // A state the form being drawn found saved is kept, to be put back at its end.
                    if let (Some(gs), Some(floor)) = (popped, self.floors.last_mut()) {
                        if self.ts_stack.len() < floor.states {
                            floor.states = self.ts_stack.len();
                            floor.popped_states.push((gs, saved.clone()));
                        }
                    }
                    self.ts = TextState {
                        text_matrix: self.ts.text_matrix,
                        line_matrix: self.ts.line_matrix,
                        ..saved
                    };
                }
            }
            ConcatMatrix => {
                let m = matrix_operands(operands)?;
                let ctm = m.then(self.gs.ctm);
                if ctm != self.gs.ctm {
                    self.text_drawn_since_placement = false;
                }
                self.gs.ctm = ctm;
            }

            // --- text object boundaries ---
            BeginText => {
                self.ts.begin_text();
                self.text_drawn_since_placement = false;
            }
            // Decision #139: the clip a mode-7 run adds takes effect here. Records are numbered in
            // order, so those not yet armed are the last ones, armed at once: arming every record
            // at every `ET` was quadratic in a page's mode-7 objects.
            // The clip intersects the one in force, and stands until `Q` (review); it is the
            // glyphs set in every clipping mode, not the mode-7 records alone (fifth review).
            EndText => {
                self.clip_text.arm();
                if let Some(added) = self.gs.text_clip_glyphs.take() {
                    self.gs.text_clip =
                        Some(added.clip_to(self.gs.text_clip).unwrap_or(PathRect {
                            x0: f64::MAX,
                            y0: f64::MAX,
                            x1: f64::MIN,
                            y1: f64::MIN,
                        }));
                }
            }

            // --- text state ---
            CharSpacing => self.ts.char_spacing = num(operands, 0)?,
            WordSpacing => self.ts.word_spacing = num(operands, 0)?,
            HorizontalScale => self.ts.horizontal_scale = num(operands, 0)? / 100.0,
            Leading => self.ts.leading = num(operands, 0)?,
            RenderMode => self.ts.render_mode = num(operands, 0)? as i64,
            Rise => self.ts.rise = num(operands, 0)?,
            SelectFont => {
                let name = name_operand(operands, 0)?;
                self.ts.font_size = num(operands, 1)?;
                self.ts.font_id = Some(name.into());
            }

            // --- text positioning ---
            NextLine => {
                let (tx, ty) = (num(operands, 0)?, num(operands, 1)?);
                self.ts.next_line_offset(tx, ty);
                self.text_drawn_since_placement = false;
            }
            NextLineSetLeading => {
                let (tx, ty) = (num(operands, 0)?, num(operands, 1)?);
                self.ts.leading = -ty;
                self.ts.next_line_offset(tx, ty);
                self.text_drawn_since_placement = false;
            }
            SetTextMatrix => {
                let m = matrix_operands(operands)?;
                self.ts.set_matrix(m);
                self.text_drawn_since_placement = false;
            }
            NextLineByLeading => {
                self.ts.next_line();
                self.text_drawn_since_placement = false;
            }

            // --- text showing: all four, including the one pdf-inspector omits ---
            ShowText => {
                self.text_operators = self.text_operators.saturating_add(1);
                let bytes = string_operand(operands, 0)?;
                self.show(&bytes, &[])?;
            }
            ShowTextAdjusted => {
                self.text_operators = self.text_operators.saturating_add(1);
                let items = array_operand(operands, 0)?;
                self.show_adjusted(&items)?;
            }
            NextLineShowText => {
                self.text_operators = self.text_operators.saturating_add(1);
                self.ts.next_line();
                self.text_drawn_since_placement = false;
                let bytes = string_operand(operands, 0)?;
                self.show(&bytes, &[])?;
            }
            NextLineShowTextSpacing => {
                self.text_operators = self.text_operators.saturating_add(1);
                // `aw ac string "` — sets word and char spacing, then behaves as `'`.
                self.ts.word_spacing = num(operands, 0)?;
                self.ts.char_spacing = num(operands, 1)?;
                self.ts.next_line();
                self.text_drawn_since_placement = false;
                let bytes = string_operand(operands, 2)?;
                self.show(&bytes, &[])?;
            }

            // --- marked content: the mcid bridge ---
            //
            // v1-S3 also keeps the **tag**, which v0 discarded. Without it an `/Artifact`
            // sequence is indistinguishable from body text, and the only two ways to handle
            // artifacts are then "treat running heads as prose" or "delete them" — the second
            // being an undeclared document mutation (parity checklist O21/O22).
            BeginMarkedContentProps => {
                let tag = marked_content_tag(operands);
                let artifact = is_artifact(tag);
                if props_given_by_name(operands) {
                    // The id may exist and this reader did not see it. Counted so the artifact
                    // can say so: an unread id and an absent id are different facts, and only
                    // one of them means "this content is outside the structure tree".
                    self.props_by_name = self.props_by_name.saturating_add(1);
                }
                if carries_alternate_text(operands) {
                    self.alternate_texts = self.alternate_texts.saturating_add(1);
                }
                // `docs/30-FORM-XOBJECTS-SCOPE.md` §7: an `/MCID` opened inside a form indexes
                // the form's own `/StructParents`, which this reader does not open. Read as the
                // page's, it would bind the form's text to whatever element the page's id names.
                let mut mcid = mcid_from_props(operands);
                if !self.form_stack.is_empty() && mcid.take().is_some() {
                    self.form_mcids = self.form_mcids.saturating_add(1);
                }
                // Decision #139: `/OC` names its group in the `/Properties` of the stream it is
                // in — the form's inside a form (PDF 32000-1 §8.11.3.2).
                let layer = match (tag, operands.get(1)) {
                    (Some(b"OC"), Some(lopdf::Object::Name(name))) => {
                        match self.form_stack.last() {
                            Some((_, form, _)) => form.layers.get(name).copied(),
                            None => self.layers.get(name).copied(),
                        }
                    }
                    _ => None,
                };
                self.open_sequence(artifact, mcid, layer);
            }
            BeginMarkedContent => {
                // `BMC` carries no property list, so there is no id to capture and none is
                // invented.
                self.open_sequence(is_artifact(marked_content_tag(operands)), None, None);
            }
            EndMarkedContent => {
                // A sequence the form being drawn found open is kept, to be put back at its end.
                if let (Some(m), Some(floor)) = (self.mc_stack.pop(), self.floors.last_mut()) {
                    if self.mc_stack.len() < floor.sequences {
                        floor.sequences = self.mc_stack.len();
                        floor.popped_sequences.push(m);
                    }
                }
            }
            MarkedPoint | MarkedPointProps => {}

            // --- acknowledged no-ops -------------------------------------------------------
            //
            // Every arm below names a standard operator this profile does not need in order to
            // place a glyph. They are listed individually rather than collapsed into a wildcard
            // so that "we do not interpret `rg`" is a decision someone wrote down, and so that a
            // NEW operator cannot join them by accident.
            //
            // Line and colour state:
            LineJoin | MiterLimit | RenderingIntent | Flatness => {}
            // Decision #139: not resolved, so what it sets is not known — an alpha of nought makes
            // a fill painted under it no background at all.
            ExtGState => {
                self.gs.ext_gstate = true;
                let plain = match self.form_stack.last() {
                    Some((_, form, _)) => &form.plain_states,
                    None => &self.plain_states,
                };
                if !matches!(operands.first(), Some(lopdf::Object::Name(n)) if plain.contains(n)) {
                    self.gs.text_blends = true;
                }
            }
            // Decision #105: a stroke's width, cap and dash, for a straight line stroked wide as a
            // chart's bar. Operands that are not numbers stroke no bar rather than stopping the
            // parse.
            LineWidth => self.gs.line_width = num(operands, 0).unwrap_or(0.0),
            LineCap => self.gs.line_cap = num(operands, 0).map_or(0, |cap| cap as i64),
            DashPattern => {
                self.gs.dashed = matches!(
                    operands.first(),
                    Some(lopdf::Object::Array(dashes)) if !dashes.is_empty()
                );
            }
            // `point-labels-v1`: the stroke colour, read as the fill colour is.
            StrokeColor | StrokeColorN | StrokeGray | StrokeRgb | StrokeCmyk => {
                self.gs.stroke = crate::text_state::Fill::of(operands);
                // Decision #154: as `fill_device` for the fill.
                self.gs.stroke_device |= matches!(op, StrokeGray | StrokeRgb | StrokeCmyk);
            }
            StrokeColorSpace => {
                self.gs.stroke = crate::text_state::Fill::UNKNOWN;
                self.gs.stroke_device = matches!(
                    operands.first(),
                    Some(lopdf::Object::Name(n))
                        if matches!(n.as_slice(), b"DeviceGray" | b"DeviceRGB" | b"DeviceCMYK")
                );
            }
            // Decision #42: the fill colour, which a chart's bars are told apart by. Operands that
            // are not numbers set a colour this reader does not know rather than stopping the parse:
            // a page that parsed before still parses. Naming a space resets the colour to one not
            // yet known.
            FillGray | FillRgb | FillCmyk | FillColor | FillColorN => {
                self.gs.fill = crate::text_state::Fill::of(operands);
                self.gs.fill_initial = false;
                // Decision #139: `g`, `rg` and `k` name their device space; `sc` and `scn` paint
                // in the space `cs` named last.
                self.gs.fill_device |= matches!(op, FillGray | FillRgb | FillCmyk);
                // Decision #156: and how many components the space they paint in has.
                match op {
                    FillGray => self.gs.fill_space = 1,
                    FillRgb => self.gs.fill_space = 3,
                    FillCmyk => self.gs.fill_space = 4,
                    _ => {}
                }
            }
            FillColorSpace => {
                self.gs.fill = crate::text_state::Fill::UNKNOWN;
                self.gs.fill_initial = true;
                self.gs.fill_device = matches!(
                    operands.first(),
                    Some(lopdf::Object::Name(n))
                        if matches!(n.as_slice(), b"DeviceGray" | b"DeviceRGB" | b"DeviceCMYK")
                );
                // Decision #156: or one whose components read as a device colour's.
                let spaces = match self.form_stack.last() {
                    Some((_, form, _)) => &form.colour_spaces,
                    None => &self.colour_spaces,
                };
                self.gs.fill_space = match operands.first() {
                    Some(lopdf::Object::Name(n)) => match n.as_slice() {
                        b"DeviceGray" => 1,
                        b"DeviceRGB" => 3,
                        b"DeviceCMYK" => 4,
                        named => spaces.get(named).copied().unwrap_or(0),
                    },
                    _ => 0,
                };
            }
            // --- path construction: interpreted as of v1-S1 ---------------------------------
            //
            // These were acknowledged-skips through v0.1. A ruled table is a table the document
            // *drew*, so the ruling lines are evidence and have to be read (`docs/history/08-V1-SCOPE.md`
            // §5). Only axis-aligned geometry is captured, and only after a painting operator
            // says ink reached the page.
            Rectangle => {
                // `re x y w h` — a complete subpath in its own right.
                let (x, y, w, h) = (
                    num(operands, 0)?,
                    num(operands, 1)?,
                    num(operands, 2)?,
                    num(operands, 3)?,
                );
                let a = self.gs.ctm.apply(x, y);
                let b = self.gs.ctm.apply(x + w, y + h);
                // All four corners: under a rotated CTM two of them do not bound the rest.
                for p in [
                    a,
                    b,
                    self.gs.ctm.apply(x + w, y),
                    self.gs.ctm.apply(x, y + h),
                ] {
                    self.grow_path_box(p);
                }
                // A rotated or skewed CTM turns a rectangle into a parallelogram. Capturing its
                // bounding box would invent edges the document never drew, so it is dropped.
                if self.ctm_is_axis_aligned() {
                    self.pending.push(PathRect::from_corners(a, b));
                } else {
                    self.path_shaped = true;
                }
                let before = std::mem::take(&mut self.subpath);
                self.note_shape(&before);
                // Decision #139: the rectangle is a subpath, and so is a line drawn before it.
                self.path_subpaths += 1 + usize::from(before.points.len() >= 2);
                if before.vertices.len() >= 2 {
                    self.pending_polylines.push(before.vertices);
                }
            }
            MoveTo => {
                self.flush_subpath();
                let p = self.gs.ctm.apply(num(operands, 0)?, num(operands, 1)?);
                self.grow_path_box(p);
                self.subpath.points.push(p);
                self.subpath.vertices.push(p);
            }
            LineTo => {
                let p = self.gs.ctm.apply(num(operands, 0)?, num(operands, 1)?);
                self.grow_path_box(p);
                if let Some(&prev) = self.subpath.points.last() {
                    // A diagonal is not a ruling line, and a rectangle inferred from one would be
                    // an edge nobody drew.
                    if !approx_eq(prev.0, p.0) && !approx_eq(prev.1, p.1) {
                        self.subpath.disqualified = true;
                    }
                }
                // Decision #88: a side measured from where the subpath stands, a curve's end
                // included, for a rounded bar's straight sides.
                if let Some(&prev) = self.subpath.vertices.last() {
                    if !approx_eq(prev.0, p.0) && !approx_eq(prev.1, p.1) {
                        self.subpath.slanted = true;
                    } else if !approx_eq(prev.0, p.0) || !approx_eq(prev.1, p.1) {
                        self.subpath.sides += 1;
                    }
                }
                self.subpath.points.push(p);
                self.subpath.vertices.push(p);
            }
            ClosePath => self.flush_subpath(),
            // **Curves are never tessellated into ruling lines.** Flattening a Bézier would
            // manufacture straight edges for a table the document drew with curves — the
            // clearest possible case of inventing geometry. The subpath is disqualified instead.
            //
            // The figure rule reads a curve's box from its points and control points, which hold
            // the curve: a Bézier lies inside the hull of its four.
            CurveTo | CurveToV | CurveToY => {
                let mut end = None;
                for i in (0..operands.len() / 2).map(|k| 2 * k) {
                    // Read where it can be, and skipped where it cannot: a curve was never
                    // refused for its operands before this rule read them.
                    if let (Ok(x), Ok(y)) = (num(operands, i), num(operands, i + 1)) {
                        let p = self.gs.ctm.apply(x, y);
                        self.grow_path_box(p);
                        // Decision #88: every point a curve names but its last is a control point.
                        self.subpath.controls.extend(end.replace(p));
                    }
                }
                self.subpath.disqualified = true;
                // `point-labels-v1`: where the curve ends is a point of the line it draws.
                self.subpath.vertices.extend(end);
            }

            // --- painting: ink reached the page, so the pending rectangles are real ----------
            Stroke
            | CloseStroke
            | Fill
            | FillObsolete
            | FillEvenOdd
            | FillStroke
            | FillStrokeEvenOdd
            | CloseFillStroke
            | CloseFillStrokeEvenOdd => {
                self.flush_subpath();
                let strokes = !matches!(op, Fill | FillObsolete | FillEvenOdd);
                let fills = !matches!(op, Stroke | CloseStroke);
                let shaped = std::mem::take(&mut self.path_shaped);
                let subpaths = std::mem::take(&mut self.path_subpaths);
                let unwalked = std::mem::take(&mut self.path_unwalked);
                self.compose_path(strokes, fills, shaped || unwalked, subpaths);
                // Decision #105: a path whose middle the page clips away is no chart's, nor the fill
                // beneath an inset cell.
                let gone = self
                    .path_box
                    .is_some_and(|b| self.outside_clip(((b.x0 + b.x1) / 2.0, (b.y0 + b.y1) / 2.0)));
                // Decision #139: what a fill covered, in its colour only where the path is one
                // rectangle and nothing else — a second subpath may cut a hole in it, a rectangle
                // drawn with each corner named twice among them (review) — the page does not clip,
                // filled in a device colour under no `gs` this reader does not read.
                if let (true, Some(b)) = (fills, self.path_box) {
                    let one = subpaths == 1
                        && matches!(&self.pending[..], [r] if r.contains(&b) && b.contains(r));
                    let plain = self.gs.fill_device && !self.gs.ext_gstate;
                    let compared = one && !shaped && !gone && plain;
                    self.paint(b, compared.then_some(self.gs.fill));
                }
                // Decision #139: what a stroke covered, in no colour: each rectangle's four edges
                // and each axis-aligned line, half the line's width either side, where the path is
                // nothing else; the path's whole box so widened where it is anything more.
                if let (true, Some(b)) = (strokes, self.path_box) {
                    let m = self.gs.ctm;
                    let half =
                        self.gs.line_width.abs() * length(m.a, m.c).max(length(m.b, m.d)) / 2.0;
                    let wide = |r: PathRect| PathRect {
                        x0: r.x0 - half,
                        y0: r.y0 - half,
                        x1: r.x1 + half,
                        y1: r.y1 + half,
                    };
                    let mut bands: Vec<PathRect> = Vec::new();
                    if !shaped && subpaths == self.pending.len() + self.pending_segments.len() {
                        for r in &self.pending {
                            let edge = |x0, y0, x1, y1| wide(PathRect { x0, y0, x1, y1 });
                            bands.push(edge(r.x0, r.y0, r.x1, r.y0));
                            bands.push(edge(r.x0, r.y1, r.x1, r.y1));
                            bands.push(edge(r.x0, r.y0, r.x0, r.y1));
                            bands.push(edge(r.x1, r.y0, r.x1, r.y1));
                        }
                        bands.extend(self.pending_segments.iter().map(|s| {
                            wide(PathRect {
                                x0: s.x0,
                                y0: s.y0,
                                x1: s.x1,
                                y1: s.y1,
                            })
                        }));
                    } else {
                        bands.push(wide(b));
                    }
                    for band in bands {
                        self.paint(band, None);
                    }
                }
                if let Some(b) = self.path_box.take() {
                    self.painted.push((b, shaped));
                    // `point-labels-v1`: a small, near-square filled path is a mark.
                    let (w, h) = (b.x1 - b.x0, b.y1 - b.y0);
                    if fills
                        && !gone
                        && (1.0..=15.0).contains(&w)
                        && (1.0..=15.0).contains(&h)
                        && 20.0 * (w - h).abs() <= 7.0 * w.max(h)
                    {
                        self.marks.push(FilledRect {
                            rect: b,
                            fill: self.gs.fill,
                        });
                    }
                }
                let stroke = self.gs.stroke;
                let lines = std::mem::take(&mut self.pending_polylines);
                if strokes && !gone {
                    self.polylines
                        .extend(lines.into_iter().map(|points| Polyline { points, stroke }));
                }
                if matches!(op, Fill | FillObsolete | FillEvenOdd) {
                    let fill = self.gs.fill;
                    for &rect in &self.pending {
                        self.filled_alone.push(FilledRect { rect, fill });
                        if fill.is_white() {
                            self.white.push(rect);
                        }
                        let beneath = self
                            .filled_index
                            .last_at_most(rect.contained_bound())
                            .map(|k| &self.filled[k]);
                        if beneath.is_some_and(|b| {
                            b.fill.same(fill) || (b.fill.is_white() && fill.is_white())
                        }) {
                            self.inset.push(rect);
                        }
                    }
                }
                // Decision #105: a straight line stroked solid is a bar the width of its stroke, a
                // round or square cap half a width past each end.
                if strokes && !self.gs.dashed && !gone {
                    let m = self.gs.ctm;
                    let width = self.gs.line_width.abs();
                    let (across_x, across_y) = (width * length(m.a, m.c), width * length(m.b, m.d));
                    let capped = matches!(self.gs.line_cap, 1 | 2);
                    for s in &self.pending_segments {
                        let (rect, across) = if s.is_horizontal() {
                            let end = if capped { across_x / 2.0 } else { 0.0 };
                            let rect = PathRect {
                                x0: s.x0 - end,
                                y0: s.y0 - across_y / 2.0,
                                x1: s.x1 + end,
                                y1: s.y1 + across_y / 2.0,
                            };
                            (rect, across_y)
                        } else {
                            let end = if capped { across_y / 2.0 } else { 0.0 };
                            let rect = PathRect {
                                x0: s.x0 - across_x / 2.0,
                                y0: s.y0 - end,
                                x1: s.x1 + across_x / 2.0,
                                y1: s.y1 + end,
                            };
                            (rect, across_x)
                        };
                        if across >= STROKE_BAR_MIN {
                            let fill = self.gs.stroke;
                            self.stroked
                                .push((FilledRect { rect, fill }, self.gs.line_cap == 1));
                        }
                    }
                }
                if !matches!(op, Stroke | CloseStroke) && !gone {
                    let fill = self.gs.fill;
                    for &rect in &self.pending {
                        self.filled.push(FilledRect { rect, fill });
                        self.filled_index.push(rect.as_point());
                    }
                    self.filled_repeated.extend(
                        self.pending_filled
                            .iter()
                            .map(|&rect| FilledRect { rect, fill }),
                    );
                    self.filled_rounded.extend(
                        self.pending_rounded
                            .iter()
                            .map(|&rect| FilledRect { rect, fill }),
                    );
                    self.wedges
                        .extend(self.pending_wedges.drain(..).map(|(centre, rim)| Wedge {
                            centre,
                            rim,
                            fill,
                        }));
                }
                self.pending_filled.clear();
                self.pending_rounded.clear();
                self.pending_wedges.clear();
                // Decision #154: whether the paint draws its segments as lines a reader sees.
                let solid = strokes
                    && !self.gs.dashed
                    && !(self.gs.stroke_device && self.gs.stroke.is_white());
                // And (review) its rectangles: outlined white or dashed, over no fill or a white
                // one, they draw no line a reader sees either.
                if strokes && !solid && (!fills || self.gs.fill.is_white()) {
                    self.faint.extend_from_slice(&self.pending);
                }
                self.rects.append(&mut self.pending);
                // Decision #113: a rule outlined as a polygon is drawn by its fill.
                if fills {
                    self.rects.append(&mut self.pending_rules);
                }
                self.pending_rules.clear();
                self.segments.extend(
                    self.pending_segments
                        .drain(..)
                        .map(|s| PathSegment { solid, ..s }),
                );
            }
            // `n` ends a path **without painting it**. Nothing was drawn, so nothing is a ruling
            // line — this is also the operator that ends a clip-only path.
            EndPath => {
                self.path_box = None;
                self.path_shaped = false;
                self.path_unwalked = false;
                self.path_subpaths = 0;
                self.subpath = Subpath::default();
                self.pending.clear();
                self.pending_filled.clear();
                self.pending_rounded.clear();
                self.pending_rules.clear();
                self.pending_wedges.clear();
                self.pending_segments.clear();
                self.pending_polylines.clear();
            }
            // A clip path bounds what is visible; it draws nothing. Treating one as a table edge
            // would find a grid in every document that clips to its margins.
            Clip | ClipEvenOdd => {
                // Decision #105: a clip path that is one rectangle, and nothing else, narrows the
                // clip to it. Any other shape leaves the clip as it was. One subpath, as a fill is
                // read (review): a second may cut a hole in it, a rectangle drawn with each corner
                // named twice among them.
                self.flush_subpath();
                if let ([r], Some(b), 1, false) = (
                    &self.pending[..],
                    self.path_box,
                    self.path_subpaths,
                    self.path_unwalked,
                ) {
                    let same = |p: f64, q: f64| approx_eq(p, q);
                    if same(r.x0, b.x0) && same(r.y0, b.y0) && same(r.x1, b.x1) && same(r.y1, b.y1)
                    {
                        self.gs.clip = Some(match self.gs.clip {
                            Some(c) => PathRect {
                                x0: c.x0.max(r.x0),
                                y0: c.y0.max(r.y0),
                                x1: c.x1.min(r.x1),
                                y1: c.y1.min(r.y1),
                            },
                            None => *r,
                        });
                    } else {
                        self.gs.clip_unknown = true;
                    }
                } else {
                    // Decision #139: a clip of any other shape is not known to this reader.
                    self.gs.clip_unknown = true;
                }
                self.subpath = Subpath::default();
                self.pending.clear();
                self.pending_filled.clear();
                self.pending_rounded.clear();
                self.pending_rules.clear();
                self.pending_wedges.clear();
                self.pending_segments.clear();
                self.pending_polylines.clear();
            }
            // v1-S6. `Do` names an XObject in the page's resources. An `/Image` is a placement
            // this profile records; a `/Form` is content the page draws, run where the `Do`
            // stands (`docs/30-FORM-XOBJECTS-SCOPE.md`), and one not entered is placed and
            // counted.
            //
            // **Fail-closed still applies to the OPERATOR, not to the operand.** An unrecognised
            // operator stops the parse, as it always has. A `Do` naming a resource that does not
            // resolve is a different situation: the document is malformed in a bounded way, the
            // page drew something this reader cannot describe, and refusing the whole document
            // over it would turn files that parse today into failures. It is counted, and the
            // count is declared.
            XObject => self.draw_xobject(operands)?,
            // Decision #139: a shading paints the whole clip, in no colour this reader compares.
            Shading => {
                self.paint(
                    PathRect {
                        x0: f64::MIN,
                        y0: f64::MIN,
                        x1: f64::MAX,
                        y1: f64::MAX,
                    },
                    None,
                );
                self.uncomposable("shading");
            }
            // Inline images carry their samples in the content stream itself, so there is no
            // object to address and no separate stream to digest. Counted, and declared — an
            // uncounted skip here would let "this page has no image nodes" read as "this page has
            // no images", which is the silent drop this project refuses.
            //
            // lopdf collapses the whole `BI … ID … EI` sequence into one operand-less `BI`
            // operation, and on a *filtered* inline image it recovers by scanning forward to
            // `EI`. So this arm is the only place the engine can learn one happened at all.
            BeginInlineImage => {
                self.inline_images = self.inline_images.saturating_add(1);
                // Decision #139: an image covers what lies under it.
                self.paint(PathRect::of_unit_square(self.gs.ctm), None);
                self.uncomposable("inline-image");
            }
            InlineImageData | EndInlineImage => {}
            // Type 3 glyph metrics, meaningful only inside a glyph procedure.
            Type3Width | Type3WidthBBox => {}
            // Compatibility sections: PDF 32000-1 §7.8.2 says unrecognised operators inside
            // BX/EX may be ignored. This profile does not honour that, because "may be ignored"
            // is exactly the permission that loses text. The markers themselves are no-ops.
            BeginCompat | EndCompat => {}
        }
        Ok(())
    }

    /// Show a string, optionally with per-element adjustments already applied.
    fn show(&mut self, bytes: &[u8], synthesized: &[u32]) -> Result<(), EngineError> {
        let Some(font_id) = self.ts.font_id.clone() else {
            return Err(EngineError::Malformed {
                what: "content stream".into(),
                detail: "text shown before any Tf selected a font".into(),
            });
        };
        // A form's own fonts while one is drawn, and the name a run reports is the resource path
        // that reaches it (`docs/30-FORM-XOBJECTS-SCOPE.md` §5).
        let (fonts, reported) = match self.form_stack.last() {
            Some((_, form, path)) => (&form.fonts, format!("{path}/{font_id}")),
            None => (self.fonts, font_id.to_string()),
        };
        let Some(font) = fonts.get(&*font_id).cloned() else {
            return Err(EngineError::MissingPart {
                part: format!("font resource /{reported} referenced by Tf"),
            });
        };

        // A font whose encoding this profile does not read refuses here, at the first string shown
        // with it, and not where the page lists it.
        if let Some(refusal) = font.refusal() {
            return Err(refusal);
        }
        // Decision #102: spacing of an em or more sets this string's glyphs apart, and each is a
        // run of its own ([`Self::push_glyphs`]): where it is drawn from, and its own travel.
        let spread = self.ts.font_size != 0.0 && self.ts.char_spacing >= self.ts.font_size.abs();
        // Decision #211: charged before a code is split from it, the string's bytes and the name
        // each run it makes carries, and a run for each glyph set apart. Text a code decodes to
        // past the string's bytes is charged below.
        let runs = if spread { bytes.len() } else { 1 };
        self.charge_text(
            bytes
                .len()
                .saturating_add(runs.saturating_mul(reported.len())),
        )?;
        if spread {
            self.charge(runs)?;
        }
        let (codes, partial) = font.split_codes(bytes);
        if codes.is_empty() {
            return Ok(());
        }
        // A string that ends part-way through a code: its lone last byte is read as a code, as
        // Ghostscript renders it, and the run is counted so the artifact says so (review
        // 2026-09-26). Dropping such runs instead lost 27 that renderers draw — arrows among
        // them — across three real documents, and moved later runs off where they are drawn.
        if partial > 0 {
            self.partial_code_runs = self.partial_code_runs.saturating_add(1);
        }
        // Set before decoding, so a run dropped below still counts as drawn: its text was on the
        // page, and the pen moved for the codes before the refused one.
        self.text_drawn_since_placement = true;
        // PDF 32000-1 §9.3.3: `Tw` is added to the SINGLE-BYTE code 32 only. A simple font's
        // codes are one byte (§9.6). A composite font reaches an advance only under Identity-H
        // (`fonts::load_cid_widths`; decision #80), whose codes are all two bytes, so none of its
        // codes takes `Tw`: not `<0020>`, and not a byte 0x20 the interim `/ToUnicode`-derived
        // split read alone (`composite-font-codes-from-tounicode`). If composite advances ever
        // reach a CMap with single-byte codes, this must ask the code's own length instead
        // (docs/22-WORD-BOXES-SCOPE.md §9).
        let word_spacing_applies = font.kind == crate::fonts::FontKind::Simple;

        let trm = self.ts.rendering_matrix(self.gs.ctm);
        let origin = (trm.e, trm.f);
        let mut glyphs = Vec::new();

        let mut text = String::new();
        let mut kept_codes = Vec::with_capacity(codes.len());
        let mut advance_total = 0.0f64;
        // The y half of the same travel, which `advance_total` never read (docs/22 §9 item 1).
        let mut advance_total_f = 0.0f64;
        let mut per_code = Vec::with_capacity(codes.len());
        let mut advance_known = true;

        // Set at the first code this font cannot decode. The run is then dropped, and the pen
        // still travels over every one of its codes: an undecodable code is a character this
        // reader could not name, not a glyph the document did not draw, and the codes after it
        // are drawn too. Until 2026-09-18 the loop returned here, leaving the text matrix where
        // the refused code stood, so every later run in the same text object was reported a
        // dropped run's width to the left of where the document places it (`docs/OPEN-WORK.md`
        // §6; doc 22's amendments). Ghostscript 10.06 renders the run after a 12-point
        // undecodable glyph 12 points right of where this engine used to put it.
        let mut dropped = false;
        let mut from_font = false;
        let mut code_chars = Vec::with_capacity(codes.len());
        // Decision #211: one code may decode to many characters, so the text stops growing once
        // it passes what is left of the allowance, before it is charged. What is left counts the
        // bytes the page has shown short of an operation, as `charge_text` does, so the text stops
        // where its charge would be refused and not before.
        let per = crate::budget::SHOWN_BYTES_PER_OPERATION;
        let most = bytes
            .len()
            .saturating_add(self.ops_left.saturating_mul(per))
            .saturating_add(per - 1 - self.shown_bytes % per);

        for code in codes {
            if !dropped {
                match font.decode_code(code) {
                    Ok(s) => {
                        text.push_str(&s);
                        kept_codes.push(code);
                        code_chars.push(s.chars().count());
                        if text.len() > most {
                            return Err(self.past_allowance());
                        }
                    }
                    // Decision #43: a code the declared map leaves unmapped, where the font itself
                    // states its characters — its declared encoding, a glyph name by rule, or its
                    // embedded program's own tables (`crate::font_fallback`).
                    Err(_) if font.fallback.contains_key(&code) => {
                        text.push_str(&font.fallback[&code]);
                        kept_codes.push(code);
                        code_chars.push(font.fallback[&code].chars().count());
                        from_font = true;
                        if text.len() > most {
                            return Err(self.past_allowance());
                        }
                    }
                    Err(e) => {
                        // **v0.1: drop this run, keep the page.** Through v0 this returned `Err`
                        // and failed the whole document — one unmappable glyph anywhere and a
                        // caller got nothing, which is fail-closed but far more than the evidence
                        // requires. (The comment here claimed the run continued. It did not; the
                        // code was the truth and the comment was aspiration.)
                        //
                        // The run is dropped **whole**, not patched. Two alternatives were
                        // rejected: emitting `U+FFFD` for the hole would put a character in the
                        // evidence that the document does not contain, and silently omitting just
                        // the bad code would splice the surrounding glyphs into a word the
                        // document never wrote — undetectable downstream, and worse than losing
                        // the run.
                        //
                        // Losing a run is itself a real loss, so it is counted and declared:
                        // `extract` turns a non-zero count into `broken-font-encoding`, and a
                        // document that decodes *nothing* is still refused outright. Decoding
                        // stops at the first failure, so one string is one dropped run however
                        // many of its codes this font cannot name.
                        self.undecodable.get_or_insert_with(|| e.to_string());
                        self.dropped_runs = self.dropped_runs.saturating_add(1);
                        dropped = true;
                    }
                }
            }

            match font.advance_glyph_space(code) {
                Some(w0) => {
                    if spread {
                        // `ts.advance`'s travel without the spacing after the glyph.
                        let own = w0 * self.ts.font_size * self.ts.horizontal_scale;
                        let (at, tm) = (self.ts.rendering_matrix(self.gs.ctm), self.ts.text_matrix);
                        glyphs.push(((at.e, at.f), (own * tm.a, own * tm.b)));
                    }
                    let is_space = word_spacing_applies && code == 32;
                    let before = self.ts.text_matrix.e;
                    let before_f = self.ts.text_matrix.f;
                    self.ts.advance(w0, is_space);
                    let delta = self.ts.text_matrix.e - before;
                    advance_total += delta;
                    advance_total_f += self.ts.text_matrix.f - before_f;
                    per_code.push(delta);
                }
                None => advance_known = false,
            }
        }

        self.charge_text(text.len().saturating_sub(bytes.len()))?;
        // The pen has travelled; the run itself is not evidence and is not pushed.
        if dropped {
            return Ok(());
        }
        if from_font {
            self.fallback_runs = self.fallback_runs.saturating_add(1);
        }

        let scale = self.gs.ctm.x_scale();
        // Decision #139: the run's glyphs, from its baseline to seven tenths of its em above, from
        // its origin to where its pen ends — what paint beneath it, or paint through its clip,
        // has to meet. A string spread a glyph a run (decision #102) has a band per glyph, from
        // its own origin over its own width (review).
        let band_of = |origin: (f64, f64), travel: (f64, f64)| {
            let up = |(x, y): (f64, f64)| (x + 0.7 * trm.c, y + 0.7 * trm.d);
            let end = (origin.0 + travel.0, origin.1 + travel.1);
            let a = PathRect::from_corners(origin, up(end));
            let b = PathRect::from_corners(up(origin), end);
            PathRect {
                x0: a.x0.min(b.x0),
                y0: a.y0.min(b.y0),
                x1: a.x1.max(b.x1),
                y1: a.y1.max(b.y1),
            }
        };
        let band = band_of(
            origin,
            self.gs.ctm.apply_linear(advance_total, advance_total_f),
        );
        let spread = spread && advance_known;
        let bands: Vec<(f64, f64, PathRect)> = if spread {
            glyphs
                .iter()
                .map(|&(at, (dx, dy))| (at.0, at.1, band_of(at, self.gs.ctm.apply_linear(dx, dy))))
                .collect()
        } else {
            vec![(origin.0, origin.1, band)]
        };
        // Decision #139: compared with what lies beneath it only where the page does not clip it
        // away, the pen's travel is known — with no widths the band would be the origin alone —
        // and the font is no Type 3, whose glyph procedures paint in colours and to sizes of their
        // own.
        let type3 = matches!(
            font.widths,
            crate::fonts::WidthSource::Widths {
                type3_scale_x: Some(_),
                ..
            }
        );
        let mut matches: Vec<bool> = Vec::with_capacity(bands.len());
        for &(x, y, band) in &bands {
            let compared = !self.outside_clip((x, y)) && advance_known && !type3;
            matches.push(compared && self.fill_matches_background(band));
        }
        let run = ShownText {
            text,
            codes: kept_codes,
            code_chars,
            origin,
            advance: advance_known.then_some(advance_total * scale),
            displacement: advance_known
                .then(|| self.gs.ctm.apply_linear(advance_total, advance_total_f)),
            glyph_up: (trm.c, trm.d),
            code_advances: advance_known
                .then(|| per_code.iter().map(|d| d * scale).collect::<Vec<_>>()),
            font_id: reported,
            font_size: self.ts.font_size,
            em_scale_pt: trm.y_scale(),
            mcid: self.current_mcid(),
            artifact: self.inside_artifact(),
            synthesized_indices: synthesized.to_vec(),
            // v1-S6. Carried out of the text state so extraction can flag it. The run is pushed
            // either way — this is an observation about the run, never a reason to withhold it.
            render_mode: self.ts.render_mode,
            op_index: self.op_index,
            font,
            in_form: !self.form_stack.is_empty(),
            clipped: self.outside_clip(origin),
            layer: self.layer(),
            // Decision #139: a run the page clips away is hidden by the clip, not by its colour,
            // and is not compared.
            fill_matches_background: matches[0],
            clips_paint: false,
        };
        // Decision #139: text painted shows a mode-7 clip it is drawn through; a run that sets one
        // waits for the paint that would show it, and leaves the paint after it of no shape this
        // reader knows — as does a run set as a clip in mode 4, 5 or 6.
        // Text a layer switches off, or a clip keeps from the page, paints nothing (review).
        // Fifth review: a Type 3 font's glyphs are hidden by mode 3 alone and join no clip
        // (32000-1 §9.3.6), so in mode 7 they paint. They still leave the clip of no shape known:
        // Ghostscript clips away all paint after a text object of them alone. A text object's
        // clip is its glyphs in every clipping mode, not in mode 7 alone.
        let first = self.shown.len();
        let clips = (4..=7).contains(&self.ts.render_mode) && !type3;
        let clip_only = clips && self.ts.render_mode == 7;
        if self.ts.render_mode != 3 && !clip_only && self.layer() != Some(crate::layers::Layer::Off)
        {
            for &(_, _, band) in &bands {
                if let Some(shown) = self.shown_part(band) {
                    self.through_clip_text(&shown);
                }
            }
        }
        if (4..=7).contains(&self.ts.render_mode) {
            self.gs.clip_unknown = true;
        }
        if clips {
            let boxes = bands.iter().map(|&(_, _, band)| band);
            let boxes = boxes.chain(self.gs.text_clip_glyphs);
            self.gs.text_clip_glyphs = boxes.reduce(|a, b| PathRect {
                x0: a.x0.min(b.x0),
                y0: a.y0.min(b.y0),
                x1: a.x1.max(b.x1),
                y1: a.y1.max(b.y1),
            });
        }
        // Decision #211: owed to the document's budget before it is kept, a run for each glyph set
        // apart, each carrying the font's name.
        let runs = if spread { glyphs.len() } else { 1 };
        let carried = run.codes.len().saturating_add(run.text.len());
        self.keep(
            runs,
            carried.saturating_add(runs.saturating_mul(run.font_id.len())),
        )?;
        if spread {
            self.push_glyphs(run, glyphs, &matches, scale);
        } else {
            self.last_run = Some(self.shown.len());
            self.shown.push(run);
        }
        if clip_only {
            let (forms, states) = (self.form_stack.len(), self.gs_stack.len());
            for (index, &(_, _, band)) in (first..self.shown.len()).zip(&bands) {
                self.clip_text.push(ClipText {
                    index,
                    forms,
                    states,
                    band,
                });
            }
        }

        Ok(())
    }

    /// **A string set under character spacing of an em or more is a run per glyph, each its own
    /// width** (decision #102): `run` pushed a code at a time, each from the origin its glyph is
    /// drawn from, its advance and box the glyph's own width, so the spacing after a glyph is a
    /// gap between runs and not part of one.
    ///
    /// Spacing that wide sets glyphs apart as columns are. `KEY.2014` p103 sets each row of figures
    /// as one `TJ` under 3.59 ems of `Tc`, a number as wide closing it between strings: `(32)` is
    /// the `3` ending one value and the `2` starting the next. Read a run per string, each box
    /// spanned the gap between two columns, and the row read as one cell, `32483380`, where the
    /// page draws `3`, `24`, `83` and `380`. 40 of ParseBench's 503 table pages set strings so, and
    /// none of the gate's documents. Spacing under an em — the tracking of ordinary type — keeps a
    /// string one run, and so does a string holding a code of no known width, which has no box.
    fn push_glyphs(
        &mut self,
        mut run: ShownText,
        glyphs: Vec<Glyph>,
        matches: &[bool],
        scale: f64,
    ) {
        debug_assert_eq!(
            glyphs.len(),
            run.codes.len(),
            "one origin and travel per code"
        );
        let text = std::mem::take(&mut run.text);
        let codes = std::mem::take(&mut run.codes);
        let code_chars = std::mem::take(&mut run.code_chars);
        run.code_advances = None;
        let mut chars = text.chars();
        for (((origin, (dx, dy)), (code, n)), &matches) in glyphs
            .into_iter()
            .zip(codes.into_iter().zip(code_chars))
            .zip(matches)
        {
            self.last_run = Some(self.shown.len());
            let clipped = self.outside_clip(origin);
            self.shown.push(ShownText {
                clipped,
                fill_matches_background: matches,
                text: chars.by_ref().take(n).collect(),
                codes: vec![code],
                code_chars: vec![n],
                origin,
                advance: Some(dx * scale),
                displacement: Some(self.gs.ctm.apply_linear(dx, dy)),
                code_advances: Some(vec![dx * scale]),
                ..run.clone()
            });
        }
    }

    /// `Do` — run the form it names, record an image placement, or count a name that did not
    /// resolve (v1-S6; forms `docs/30-FORM-XOBJECTS-SCOPE.md`).
    ///
    /// # The unit square is the whole trick
    ///
    /// A PDF image is defined on the unit square: whatever its pixel dimensions, the content
    /// stream draws it into `(0,0)…(1,1)` and the current transformation matrix decides where
    /// that lands and how big it is (32000-1 §8.9.5.2). So the area a placement covers is exactly
    /// the CTM applied to four corners — a real measurement of the document's own matrix, not an
    /// inference, and specifically **not** the bitmap's `/Width` and `/Height`, which are a
    /// different quantity in different units and would be a box derived from a property that is
    /// not a box.
    ///
    /// All four corners are kept rather than a bounding box, because whether the placement is
    /// axis-aligned is decided from them further downstream. A rotated image genuinely covers a
    /// parallelogram, and its bounding box claims page area the picture does not cover.
    ///
    /// # What is not resolved here
    ///
    /// The XObject's `/Subtype`. This module has an object id and no document, by design — the
    /// interpreter never held a `Document` and giving it one to look up a subtype would hand the
    /// content-stream reader the whole object graph. Extraction sorts `/Image` from `/Form`,
    /// where the document is already in scope.
    fn draw_xobject(&mut self, operands: &[lopdf::Object]) -> Result<(), EngineError> {
        let name = match operands.first() {
            Some(lopdf::Object::Name(n)) => String::from_utf8_lossy(n).into_owned(),
            // `Do` with no operand, or an operand that is not a name. The document is malformed;
            // nothing here can say what it meant to draw.
            _ => {
                self.unresolved_xobjects = self.unresolved_xobjects.saturating_add(1);
                self.paint(PathRect::of_unit_square(self.gs.ctm), None);
                self.uncomposable("image-not-loaded");
                return Ok(());
            }
        };
        // Inside a form, the name is the form's own resource.
        let names = match self.form_stack.last() {
            Some((_, form, _)) => Some(&form.xobjects),
            None => self.xobjects.as_ref(),
        };
        let Some(object) = names.and_then(|x| x.get(&name)).copied() else {
            self.unresolved_xobjects = self.unresolved_xobjects.saturating_add(1);
            // Decision #139: what it drew is not known, so what lies beneath is not either.
            self.paint(PathRect::of_unit_square(self.gs.ctm), None);
            self.uncomposable("image-not-loaded");
            return Ok(());
        };
        // `docs/30-FORM-XOBJECTS-SCOPE.md` §7. A form that draws itself, directly or through
        // another, has no finite reading, and nesting has a bound; either `Do` is not entered, and
        // its placement is counted below with every other form this reader did not run.
        let enterable = self.form_stack.len() < MAX_FORM_DEPTH
            && !self.form_stack.iter().any(|(id, ..)| *id == object);
        if let (Some(resolve), true) = (self.forms, enterable) {
            match resolve(object)? {
                Lookup::Form(form) => return self.draw_form(object, form, &name),
                Lookup::PastLimit => return Err(self.past_allowance()),
                Lookup::NotRun => {}
            }
        }
        let m = self.gs.ctm;
        // Decision #139: an image covers what lies under it.
        self.paint(PathRect::of_unit_square(m), None);
        self.compose_image(self.images.len(), PathRect::of_unit_square(m));
        self.images.push(ImagePlacement {
            object,
            corners: [
                m.apply(0.0, 0.0),
                m.apply(1.0, 0.0),
                m.apply(1.0, 1.0),
                m.apply(0.0, 1.0),
            ],
            shown: if self.layer() == Some(crate::layers::Layer::Off) {
                None
            } else {
                self.shown_part(PathRect::of_unit_square(m))
            },
        });
        Ok(())
    }

    /// Run `form` where a `Do` draws it, as PDF 32000-1 §8.10.1 paints one: the graphics state
    /// saved, `/Matrix` concatenated to the CTM, the form's own resources in scope, and the state
    /// restored after (`docs/30-FORM-XOBJECTS-SCOPE.md` §4).
    ///
    /// **Everything the page's own operators read is restored**: the text state, the open
    /// marked-content sequences, the path being built, and whether text was drawn since the pen
    /// was placed. So the page's own runs come out as they did before forms were entered, whatever
    /// the form does — a `Tf` inside it, a `Q` it never matched, an `EMC` too many.
    ///
    /// **The rectangles and lines a form paints are not kept** (§8). The ruled rule builds one
    /// lattice from every rectangle on a page, and forms commonly paint page furniture: on
    /// opendataloader-bench a header tab drawn by a form broke the 13 x 4 and 10 x 4 tables two
    /// pages drew themselves, TEDS 0.1728 -> 0.1343, while no table on ParseBench's 503 table
    /// pages was found through a form's ink. Its text and images are the page's.
    fn draw_form(
        &mut self,
        id: lopdf::ObjectId,
        form: Arc<Form>,
        name: &str,
    ) -> Result<(), EngineError> {
        let path = match self.form_stack.last() {
            Some((_, _, outer)) => format!("{outer}/{name}"),
            None => name.to_owned(),
        };
        let painted = (
            self.rects.len(),
            self.segments.len(),
            self.white.len(),
            self.inset.len(),
            self.filled_alone.len(),
        );
        let saved = (
            self.gs,
            self.ts.clone(),
            self.text_drawn_since_placement,
            self.last_run.take(),
            self.last_run_chars,
            std::mem::take(&mut self.subpath),
            std::mem::take(&mut self.pending),
            std::mem::take(&mut self.pending_segments),
            self.path_box.take(),
            std::mem::take(&mut self.path_shaped),
            std::mem::take(&mut self.path_subpaths),
        );
        self.gs.ctm = form.matrix.then(self.gs.ctm);
        // Decision #139: the form's `/BBox` clips what it paints.
        if let Some([x0, y0, x1, y1]) = form.bbox {
            let square = Matrix::new(x1 - x0, 0.0, 0.0, y1 - y0, x0, y0);
            let bbox = PathRect::of_unit_square(square.then(self.gs.ctm));
            self.gs.form_clip = Some(bbox.clip_to(self.gs.form_clip).unwrap_or(PathRect {
                x0: f64::MAX,
                y0: f64::MAX,
                x1: f64::MIN,
                y1: f64::MIN,
            }));
        }
        // Decision #156 (review): a `/BBox` the form's matrix turns by other than a quarter clips to
        // its turned shape, which no one rectangle holds.
        if form.bbox.is_some() && !self.ctm_is_axis_aligned() {
            self.gs.clip_unknown = true;
        }
        self.form_stack.push((id, Arc::clone(&form), path));
        self.floors.push(Floor {
            states: self.gs_stack.len(),
            sequences: self.mc_stack.len(),
            ..Floor::default()
        });
        let mut outcome = Ok(());
        // Each run costs what holding the form does (decision #210): its operands beyond what its
        // operations cover are charged before it runs, and each operation as it runs. A run that
        // cannot pay for its operands has nothing left for its first operation, and stops there.
        let operands = form.cost - form.operations.len();
        self.ops_left = self.ops_left.saturating_sub(operands);
        self.ops_run = self.ops_run.saturating_add(operands);
        for op in &form.operations {
            if self.ops_left == 0 {
                outcome = Err(self.past_allowance());
                break;
            }
            self.ops_left -= 1;
            self.ops_run = self.ops_run.saturating_add(1);
            outcome = self.step(op);
            if outcome.is_err() {
                break;
            }
        }
        self.form_stack.pop();
        if let Some(floor) = self.floors.pop() {
            self.gs_stack.truncate(floor.states);
            self.ts_stack.truncate(floor.states);
            for (gs, ts) in floor.popped_states.into_iter().rev() {
                self.gs_stack.push(gs);
                self.ts_stack.push(ts);
            }
            self.mc_stack.truncate(floor.sequences);
            self.mc_stack
                .extend(floor.popped_sequences.into_iter().rev());
        }
        self.rects.truncate(painted.0);
        self.white.truncate(painted.2);
        self.inset.truncate(painted.3);
        self.filled_alone.truncate(painted.4);
        self.segments.truncate(painted.1);
        (
            self.gs,
            self.ts,
            self.text_drawn_since_placement,
            self.last_run,
            self.last_run_chars,
            self.subpath,
            self.pending,
            self.pending_segments,
            self.path_box,
            self.path_shaped,
            self.path_subpaths,
        ) = saved;
        self.prune_clip_text();
        outcome
    }

    /// The page's forms, shown text or mode-7 runs read and left ran past its operation allowance:
    /// recorded, so the page is read again alone or refused under the page ceiling
    /// (`crate::budget`).
    fn past_allowance(&mut self) -> EngineError {
        self.ops_exhausted = true;
        EngineError::ResourceLimit {
            limit: "content operations a page runs through its form XObjects, or its shown text \
                    or the mode-7 runs it reads and leaves cost"
                .into(),
            configured: crate::budget::MAX_PAGE_OPERATIONS.to_string(),
        }
    }

    /// Charge `ops` operations to what is left of the page's allowance (decision #211).
    fn charge(&mut self, ops: usize) -> Result<(), EngineError> {
        if ops > self.ops_left {
            return Err(self.past_allowance());
        }
        self.ops_left -= ops;
        self.ops_run = self.ops_run.saturating_add(ops);
        Ok(())
    }

    /// Owe the document's budget for `runs` about to be kept and the `bytes` of codes, text and
    /// font names they carry ([`crate::budget::KEPT_BYTES_PER_RUN`]), and settle once
    /// [`crate::budget::KEPT_CHUNK`] is owed (decision #211).
    fn keep(&mut self, runs: usize, bytes: usize) -> Result<(), EngineError> {
        if self.kept.is_none() {
            return Ok(());
        }
        let per = crate::budget::KEPT_BYTES_PER_RUN;
        let before = self.kept_bytes / per;
        self.kept_bytes = self.kept_bytes.saturating_add(bytes);
        let owed = runs.saturating_add(self.kept_bytes / per - before);
        self.kept_owed = self.kept_owed.saturating_add(owed);
        if self.kept_owed >= crate::budget::KEPT_CHUNK {
            return self.settle();
        }
        Ok(())
    }

    /// Settle with the document's budget what this page owes it for the text it keeps: charged what
    /// it keeps past the credit an earlier reading was charged, and refused once the budget is
    /// spent, whichever page spent it.
    fn settle(&mut self) -> Result<(), EngineError> {
        let Some(budget) = self.kept else {
            return Ok(());
        };
        let before = self.kept_settled.saturating_sub(self.kept_credit);
        self.kept_settled = self
            .kept_settled
            .saturating_add(std::mem::take(&mut self.kept_owed));
        budget.keep(self.kept_settled.saturating_sub(self.kept_credit) - before)
    }

    /// Charge `bytes` more of shown text: one operation for every
    /// [`crate::budget::SHOWN_BYTES_PER_OPERATION`] the page has shown, counted together, so short
    /// strings pay as a long one does.
    fn charge_text(&mut self, bytes: usize) -> Result<(), EngineError> {
        let per = crate::budget::SHOWN_BYTES_PER_OPERATION;
        let before = self.shown_bytes / per;
        self.shown_bytes = self.shown_bytes.saturating_add(bytes);
        self.charge(self.shown_bytes / per - before)
    }

    /// Charge the rendering-mode-7 runs the operation just run read and left standing: one
    /// operation for every [`crate::budget::CLIP_PASSES_PER_OPERATION`] the page has read so,
    /// counted together (decision #213).
    fn charge_clip_passes(&mut self) -> Result<(), EngineError> {
        let passed = std::mem::take(&mut self.clip_text.passed);
        if passed == 0 {
            return Ok(());
        }
        let per = crate::budget::CLIP_PASSES_PER_OPERATION;
        let before = self.clip_passed / per;
        self.clip_passed = self.clip_passed.saturating_add(passed);
        self.charge(self.clip_passed / per - before)
    }

    /// `TJ` — strings interleaved with positioning adjustments.
    ///
    /// A sufficiently negative adjustment opens a word gap that the document never wrote as a
    /// space glyph. Emitting the space unflagged would put a character in the evidence the
    /// document does not contain, so it is inserted **and flagged at the point of creation**.
    ///
    /// The gap is measured from the pen, so it follows the text drawn since the pen was last
    /// placed. After a placement with nothing drawn, the number measures from the new origin and
    /// says nothing about the space after an earlier run: a space there would be invented, inside
    /// a word ('i ncluded', 'Y OUR') or beside a space the document drew.
    fn show_adjusted(&mut self, items: &[lopdf::Object]) -> Result<(), EngineError> {
        for item in items {
            match item {
                lopdf::Object::String(bytes, _) => self.show(bytes, &[])?,
                lopdf::Object::Integer(_) | lopdf::Object::Real(_) => {
                    let amount = match item {
                        lopdf::Object::Integer(i) => *i as f64,
                        lopdf::Object::Real(r) => f64::from(*r),
                        _ => unreachable!(),
                    };
                    let mut synthesized = false;
                    if amount <= TJ_SPACE_GAP_THOUSANDTHS && self.text_drawn_since_placement {
                        // Attach the synthesized space to the run that just ended, so the flag
                        // sits with the character rather than being reconstructed later. Only
                        // when text was drawn since the pen was placed: otherwise this number
                        // opens a gap from the new origin, not after that run.
                        if let Some((i, last)) = self
                            .last_run
                            .and_then(|i| Some((i, self.shown.get_mut(i)?)))
                        {
                            let idx = match self.last_run_chars {
                                Some((run, bytes, chars))
                                    if run == i && bytes == last.text.len() =>
                                {
                                    chars
                                }
                                _ => last.text.chars().count(),
                            };
                            last.text.push(' ');
                            last.synthesized_indices.push(idx as u32);
                            self.last_run_chars = Some((i, last.text.len(), idx + 1));
                            synthesized = true;
                        }
                    }
                    // Decision #211: a space grows a run already kept, so it is charged as it is
                    // written, to the page as text it shows and to what the page keeps.
                    if synthesized {
                        self.charge_text(1)?;
                        self.keep(0, crate::budget::SYNTHESIZED_SPACE_BYTES)?;
                    }
                    self.ts.adjust(amount);
                }
                other => {
                    return Err(EngineError::Malformed {
                        what: "TJ array".into(),
                        detail: format!("expected strings and numbers, found {other:?}"),
                    })
                }
            }
        }
        Ok(())
    }
}

// --- operand helpers --------------------------------------------------------------------

fn num(operands: &[lopdf::Object], i: usize) -> Result<f64, EngineError> {
    match operands.get(i) {
        Some(lopdf::Object::Integer(v)) => Ok(*v as f64),
        Some(lopdf::Object::Real(v)) => Ok(f64::from(*v)),
        Some(other) => Err(EngineError::Malformed {
            what: "operand".into(),
            detail: format!("expected a number at position {i}, found {other:?}"),
        }),
        None => Err(EngineError::Malformed {
            what: "operand".into(),
            detail: format!("missing numeric operand at position {i}"),
        }),
    }
}

/// Tolerance for "the same coordinate", in user-space units.
///
/// One hundredth of a point — the quantum text origins are already rounded to
/// (`docs/01-CONTRACT.md` §4). Coordinates closer together than the artifact can express are the
/// same coordinate, and using a different tolerance here than the wire uses would let the
/// interpreter distinguish points the artifact cannot.
pub(crate) const COORD_EPSILON: f64 = 1.0 / ethos_parser_core::QUANTUM_PER_POINT as f64;

/// The least width, in points, a straight line's stroke has as a bar (decision #105):
/// [`crate::charts::MIN_BAR`], the least side of a filled bar, which counts centipoints.
const STROKE_BAR_MIN: f64 = crate::charts::MIN_BAR as f64 / 100.0;

/// The length of `(a, b)` in IEEE arithmetic alone, the same bits on every platform, where
/// `f64::hypot` calls the platform's libm. Where the squares overflow, both are scaled by an exact
/// power of two first, so a length that large is measured as `hypot` measured it and what was
/// refused still is; an infinity is infinite and NaN stays NaN, as `hypot`'s are.
fn length(a: f64, b: f64) -> f64 {
    let l = (a * a + b * b).sqrt();
    if a.is_infinite() || b.is_infinite() {
        f64::INFINITY
    } else if l.is_infinite() {
        let k = 2f64.powi(512);
        let (x, y) = (a / k, b / k);
        (x * x + y * y).sqrt() * k
    } else {
        l
    }
}

/// The thickest rule [`outlined_rules`] reads, in points (decision #113):
/// [`crate::tables::THICK_RULE`], the thickest the ruled rule reads as one line, which counts
/// centipoints.
const OUTLINED_RULE_MAX: f64 = crate::tables::THICK_RULE as f64 / 100.0;

/// How far outside the clip rectangle, in points, a run's origin or a path's middle lies to be
/// clipped away (decision #105): a run set on the clip's edge is drawn.
const CLIP_SLACK: f64 = 1.0;

fn approx_eq(a: f64, b: f64) -> bool {
    (a - b).abs() < COORD_EPSILON
}

/// The bar a subpath draws with its ends or corners rounded (decision #88): curves and straight
/// sides only, two sides or more straight and none on a slant, and every point it reaches on the
/// edge of the box its points and control points span. A circle draws no straight side, and a
/// shape with a point inside its box is no bar.
fn rounded_bar(sub: &Subpath) -> Option<PathRect> {
    if sub.controls.is_empty() || sub.sides < 2 || sub.slanted {
        return None;
    }
    let all = || sub.vertices.iter().chain(&sub.controls);
    let x0 = all().map(|p| p.0).fold(f64::INFINITY, f64::min);
    let y0 = all().map(|p| p.1).fold(f64::INFINITY, f64::min);
    let x1 = all().map(|p| p.0).fold(f64::NEG_INFINITY, f64::max);
    let y1 = all().map(|p| p.1).fold(f64::NEG_INFINITY, f64::max);
    let on_edge = |p: &(f64, f64)| {
        approx_eq(p.0, x0) || approx_eq(p.0, x1) || approx_eq(p.1, y0) || approx_eq(p.1, y1)
    };
    sub.vertices
        .iter()
        .all(on_edge)
        .then(|| PathRect::from_corners((x0, y0), (x1, y1)))
}

/// The slice of a pie a subpath draws (decision #90): curves, and one point every other it reaches
/// lies one distance from — its centre. The points after the centre, round to it, are its arc's in
/// order. A circle has no such point.
fn wedge(sub: &Subpath) -> Option<Slice> {
    if sub.controls.is_empty() {
        return None;
    }
    let mut v = once_each(&sub.vertices);
    if v.len() > 1 && approx_eq(v[0].0, v[v.len() - 1].0) && approx_eq(v[0].1, v[v.len() - 1].1) {
        v.pop();
    }
    let dist = |a: (f64, f64), b: (f64, f64)| length(a.0 - b.0, a.1 - b.1);
    for (i, &c) in v.iter().enumerate() {
        let rim: Vec<(f64, f64)> = v[i + 1..].iter().chain(&v[..i]).copied().collect();
        let Some(&first) = rim.first() else { continue };
        let r = dist(c, first);
        if rim
            .iter()
            .all(|&p| (dist(c, p) - r).abs() <= (r / 100.0).max(0.5))
        {
            return Some((c, rim));
        }
    }
    None
}

/// Whether four points, or five closing on the first, walk a rectangle's edges: each corner once,
/// each step along one axis (decision #156, review). [`rectangle`] asks only for two `x`s and two
/// `y`s, which a path doubling back on an edge names too while enclosing nothing. A point named
/// again at once is one point (third review: `m a l a l b …` is a rectangle drawn so).
fn walks_rectangle(pts: &[(f64, f64)]) -> bool {
    let same = |a: (f64, f64), b: (f64, f64)| approx_eq(a.0, b.0) && approx_eq(a.1, b.1);
    let pts = once_each(pts);
    let pts = pts.as_slice();
    let corners = match pts.len() {
        4 => pts,
        5 if same(pts[0], pts[4]) => &pts[..4],
        _ => return false,
    };
    let step = |a: (f64, f64), b: (f64, f64)| approx_eq(a.0, b.0) != approx_eq(a.1, b.1);
    (0..4).all(|i| step(corners[i], corners[(i + 1) % 4]))
        && (0..4).all(|i| (i + 1..4).all(|j| !same(corners[i], corners[j])))
}

/// The rectangle four or five points draw — a fifth closing on the first — where they hold two
/// distinct `x`s and two distinct `y`s.
fn rectangle(pts: &[(f64, f64)]) -> Option<PathRect> {
    if pts.len() < 4 || pts.len() > 5 {
        return None;
    }
    let xs: Vec<f64> = distinct(pts.iter().map(|p| p.0));
    let ys: Vec<f64> = distinct(pts.iter().map(|p| p.1));
    (xs.len() == 2 && ys.len() == 2).then(|| PathRect::from_corners((xs[0], ys[0]), (xs[1], ys[1])))
}

/// The rules a polygon outlines (`ruled-rects-v14`, decision #113), as the rectangles a rule drawn
/// with `re` paints: some producers fill a rule's outline rather than stroke the rule.
///
/// - **A rule with bevelled or mitred ends**: four corners, two on each of two lines along one axis
///   at most [`OUTLINED_RULE_MAX`] apart — its faces, drawn one way and back — the shorter face
///   within the longer and each of its ends at most that far in, and the longer face longer than
///   that. Its box: where a rule meets another at a corner its end is cut on the slant, and its
///   longer face reaches the corner.
/// - **A frame**: ten points, a rectangle and then another inside it, each closed on its first
///   corner, at most [`OUTLINED_RULE_MAX`] in on every side. Its four sides.
///
/// Anything else outlines no rule: a slant is no rule's.
fn outlined_rules(pts: &[(f64, f64)]) -> Vec<PathRect> {
    let mut p = once_each(pts);
    if p.len() == 5 && approx_eq(p[0].0, p[4].0) && approx_eq(p[0].1, p[4].1) {
        p.pop();
    }
    if let [a, b, c, d] = p[..] {
        let swap = |(x, y): (f64, f64)| (y, x);
        let rule = [(a, b, c, d), (b, c, d, a)]
            .into_iter()
            .find_map(|(a, b, c, d)| {
                bevelled(a, b, c, d).or_else(|| {
                    bevelled(swap(a), swap(b), swap(c), swap(d)).map(|r| PathRect {
                        x0: r.y0,
                        y0: r.x0,
                        x1: r.y1,
                        y1: r.x1,
                    })
                })
            });
        return rule.into_iter().collect();
    }
    if p.len() == 10 {
        if let (Some(a), Some(b)) = (rectangle(&p[..5]), rectangle(&p[5..])) {
            let (outer, inner) = if a.contains(&b) { (a, b) } else { (b, a) };
            let gaps = [
                inner.x0 - outer.x0,
                inner.y0 - outer.y0,
                outer.x1 - inner.x1,
                outer.y1 - inner.y1,
            ];
            if gaps
                .iter()
                .all(|g| (COORD_EPSILON..=OUTLINED_RULE_MAX).contains(g))
            {
                return vec![
                    PathRect {
                        y1: inner.y0,
                        ..outer
                    },
                    PathRect {
                        y0: inner.y1,
                        ..outer
                    },
                    PathRect {
                        x1: inner.x0,
                        ..outer
                    },
                    PathRect {
                        x0: inner.x1,
                        ..outer
                    },
                ];
            }
        }
    }
    Vec::new()
}

/// [`outlined_rules`]' rule with bevelled ends whose faces `a b` and `c d` run along x: its box.
fn bevelled(a: (f64, f64), b: (f64, f64), c: (f64, f64), d: (f64, f64)) -> Option<PathRect> {
    let face = |p: (f64, f64), q: (f64, f64)| (p.0.min(q.0), p.0.max(q.0));
    let (f, g) = (face(a, b), face(c, d));
    let (long, short) = if f.1 - f.0 >= g.1 - g.0 {
        (f, g)
    } else {
        (g, f)
    };
    let within = |v: f64, lo: f64, hi: f64| lo - COORD_EPSILON <= v && v <= hi + COORD_EPSILON;
    let thick = (a.1 - c.1).abs();
    (approx_eq(a.1, b.1)
        && approx_eq(c.1, d.1)
        && (COORD_EPSILON..=OUTLINED_RULE_MAX).contains(&thick)
        && (b.0 - a.0) * (d.0 - c.0) < 0.0
        && long.1 - long.0 > OUTLINED_RULE_MAX
        && within(short.0, long.0, long.0 + OUTLINED_RULE_MAX)
        && within(short.1, long.1 - OUTLINED_RULE_MAX, long.1))
    .then(|| PathRect {
        x0: long.0,
        y0: a.1.min(c.1),
        x1: long.1,
        y1: a.1.max(c.1),
    })
}

/// The points with each point named again at once dropped: `m a l a l b` is `a`, `b`.
fn once_each(pts: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let mut out: Vec<(f64, f64)> = Vec::with_capacity(pts.len());
    for &p in pts {
        if !out
            .last()
            .is_some_and(|q| approx_eq(q.0, p.0) && approx_eq(q.1, p.1))
        {
            out.push(p);
        }
    }
    out
}

/// The distinct values in an iterator, within [`COORD_EPSILON`], sorted.
fn distinct(values: impl Iterator<Item = f64>) -> Vec<f64> {
    let mut out: Vec<f64> = Vec::new();
    for v in values {
        if !out.iter().any(|e| approx_eq(*e, v)) {
            out.push(v);
        }
    }
    out.sort_by(f64::total_cmp);
    out
}

pub(crate) fn matrix_operands(operands: &[lopdf::Object]) -> Result<Matrix, EngineError> {
    if operands.len() < 6 {
        return Err(EngineError::Malformed {
            what: "matrix operands".into(),
            detail: format!("expected six numbers, found {}", operands.len()),
        });
    }
    Ok(Matrix::new(
        num(operands, 0)?,
        num(operands, 1)?,
        num(operands, 2)?,
        num(operands, 3)?,
        num(operands, 4)?,
        num(operands, 5)?,
    ))
}

fn name_operand(operands: &[lopdf::Object], i: usize) -> Result<String, EngineError> {
    match operands.get(i) {
        Some(lopdf::Object::Name(n)) => Ok(String::from_utf8_lossy(n).to_string()),
        _ => Err(EngineError::Malformed {
            what: "operand".into(),
            detail: format!("expected a name at position {i}"),
        }),
    }
}

fn string_operand(operands: &[lopdf::Object], i: usize) -> Result<Vec<u8>, EngineError> {
    match operands.get(i) {
        Some(lopdf::Object::String(b, _)) => Ok(b.clone()),
        _ => Err(EngineError::Malformed {
            what: "operand".into(),
            detail: format!("expected a string at position {i}"),
        }),
    }
}

fn array_operand(operands: &[lopdf::Object], i: usize) -> Result<Vec<lopdf::Object>, EngineError> {
    match operands.get(i) {
        Some(lopdf::Object::Array(a)) => Ok(a.clone()),
        _ => Err(EngineError::Malformed {
            what: "operand".into(),
            detail: format!("expected an array at position {i}"),
        }),
    }
}

/// Pull `/MCID` out of a `BDC` property list.
///
/// Returns `None` when the document does not supply one. **Never invented** — Workbench rule 3.
///
/// A property list given as a *name* referring to the page's `/Properties` resource is not
/// resolved here, so its id is absent rather than wrong. That absence is a declared gap
/// (`mcid-property-list-by-name`), not a claim that the sequence had no id.
fn mcid_from_props(operands: &[lopdf::Object]) -> Option<i64> {
    match operands.get(1)? {
        lopdf::Object::Dictionary(d) => d.get(b"MCID").ok()?.as_i64().ok(),
        _ => None,
    }
}

/// Whether a `BDC`/`BMC` property list was supplied **by name** rather than inline.
///
/// PDF 32000-1 §14.6.2 allows either. A name indirects through the page's `/Properties`
/// resource dictionary, which this profile does not resolve — so the sequence may well carry an
/// `/MCID` this reader did not see. Detected so it can be declared: silently treating it as
/// "no id" would make an unread id indistinguishable from an absent one.
fn props_given_by_name(operands: &[lopdf::Object]) -> bool {
    matches!(operands.get(1), Some(lopdf::Object::Name(_)))
}

/// Whether an inline `BDC` property list carries `/ActualText`, `/Alt` or `/E` (PDF 32000-1
/// §14.9.3–§14.9.5): replacement text, an alternate description, or the expansion of an
/// abbreviation. A list given by name is not resolved here, and is counted as `props_by_name`.
fn carries_alternate_text(operands: &[lopdf::Object]) -> bool {
    match operands.get(1) {
        Some(lopdf::Object::Dictionary(d)) => [b"ActualText".as_slice(), b"Alt", b"E"]
            .iter()
            .any(|key| d.has(key)),
        _ => false,
    }
}

/// The tag operand of a `BDC`/`BMC`, which is always the first.
///
/// Returns `None` for a malformed operand rather than erroring: an unreadable tag means this
/// reader does not know whether the sequence is an artifact, and the honest consequence is to
/// treat it as ordinary content rather than to refuse a document over a marked-content label.
fn marked_content_tag(operands: &[lopdf::Object]) -> Option<&[u8]> {
    match operands.first()? {
        lopdf::Object::Name(n) => Some(n.as_slice()),
        _ => None,
    }
}

/// Whether a marked-content tag is `/Artifact`.
///
/// Compared exactly. `/Artifact` is a standard tag with a fixed spelling (§14.8.2.2), and
/// accepting near-misses would mean deciding that some other tag the document chose means
/// "furniture" — which is the document's call, not this reader's.
fn is_artifact(tag: Option<&[u8]>) -> bool {
    tag == Some(b"Artifact".as_slice())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **The backdrop's index gives what reading every paint back to front gives** (decision
    /// #139): over areas from a point to the whole page and beyond, and bands of every size, the
    /// last paint touching a band is the same paint either way.
    #[test]
    fn the_backdrop_index_finds_the_last_paint_touching_a_band() {
        let mut seed: u64 = 0x2545_f491_4f6c_dd1d;
        let mut next = |span: f64| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            (seed >> 33) as f64 / f64::from(1u32 << 31) * span
        };
        let mut rect = |size: f64| {
            let (x, y) = (next(700.0) - 50.0, next(900.0) - 50.0);
            let (w, h) = (next(size), next(size));
            PathRect {
                x0: x,
                y0: y,
                x1: x + w,
                y1: y + h,
            }
        };
        let mut backdrop = Backdrop::default();
        let mut checked = 0;
        for k in 0..3000 {
            let size = [4.0, 40.0, 400.0, 2000.0, 9000.0][k % 5];
            backdrop.push(rect(size), (k % 3 == 0).then_some(Fill::BLACK));
            if k % 7 == 0 {
                let band = rect([2.0, 30.0, 900.0][k % 3]);
                let brute = backdrop.paints.iter().rposition(|(a, _)| a.touches(&band));
                let indexed = backdrop
                    .last_touching(&band)
                    .map(|p| std::ptr::from_ref(p) as usize);
                let expected = brute.map(|i| std::ptr::from_ref(&backdrop.paints[i]) as usize);
                assert_eq!(indexed, expected, "paint {k}, band {band:?}");
                checked += 1;
            }
        }
        // Then a square, 400 dots on it, more than a band reads of its cells' lists, and bands on
        // it between them: the last paint touching each is the square, behind the dots.
        let square = PathRect {
            x0: 1000.0,
            y0: 1000.0,
            x1: 1031.0,
            y1: 1031.0,
        };
        backdrop.push(square, Some(Fill::BLACK));
        let mut beneath = 0;
        for n in 0..400 {
            let (x, y) = (
                1000.0 + f64::from(n % 20) * 1.5,
                1000.0 + f64::from(n / 20) * 1.5,
            );
            backdrop.push(
                PathRect {
                    x0: x,
                    y0: y,
                    x1: x + 0.5,
                    y1: y + 0.5,
                },
                None,
            );
            if n % 3 == 0 {
                let band = PathRect {
                    x0: x + 0.75,
                    y0: y + 0.75,
                    x1: x + 1.0 + next(2.0),
                    y1: y + 1.0,
                };
                let brute = backdrop.paints.iter().rposition(|(a, _)| a.touches(&band));
                let indexed = backdrop
                    .last_touching(&band)
                    .map(|p| std::ptr::from_ref(p) as usize);
                let expected = brute.map(|i| std::ptr::from_ref(&backdrop.paints[i]) as usize);
                assert_eq!(indexed, expected, "dot {n}, band {band:?}");
                beneath += usize::from(brute.is_some_and(|i| backdrop.paints[i].0 == square));
                checked += 1;
            }
        }
        assert!(beneath > 120 && checked > 500 && !backdrop.wide.1.is_empty());
        assert!(backdrop.cells.iter().all(|grid| !grid.is_empty()));
    }

    /// **A rectangle as [`crate::latest::Latest`] holds it contains and touches exactly where
    /// [`PathRect::contains`] and [`PathRect::touches`] say so**: over edges a hundredth of a point
    /// apart, so containment's tolerance is met exactly, and edges infinite, signed zero or not a
    /// number.
    #[test]
    fn a_rectangle_as_a_point_contains_and_touches_as_its_edges_do() {
        let edges = [
            f64::NAN,
            f64::NEG_INFINITY,
            -1.0,
            -0.0,
            0.0,
            0.01,
            0.02,
            0.99,
            1.0,
            1.01,
            2.0,
            f64::INFINITY,
        ];
        let mut seed = 0x9e37_79b9_7f4a_7c15_u64;
        let mut edge = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            edges[(seed % edges.len() as u64) as usize]
        };
        let mut rect = || PathRect {
            x0: edge(),
            y0: edge(),
            x1: edge(),
            y1: edge(),
        };
        let at_most = |p: [f64; 4], b: [f64; 4]| (0..4).all(|k| p[k] <= b[k]);
        let (mut contained, mut touched) = (0, 0);
        for _ in 0..200_000 {
            let (a, b) = (rect(), rect());
            let contains = a.contains(&b);
            assert_eq!(
                contains,
                at_most(a.as_point(), b.contained_bound()),
                "{a:?} {b:?}"
            );
            let touches = a.touches(&b);
            assert_eq!(
                touches,
                at_most(a.as_point(), b.touching_bound()),
                "{a:?} {b:?}"
            );
            contained += usize::from(contains);
            touched += usize::from(touches);
        }
        assert!(contained > 1000 && touched > 1000, "{contained} {touched}");
    }
    use std::collections::BTreeMap;

    fn ops(src: &str) -> Vec<lopdf::content::Operation> {
        lopdf::content::Content::decode(src.as_bytes())
            .expect("test content decodes")
            .operations
    }

    fn no_fonts() -> BTreeMap<String, std::sync::Arc<Font>> {
        BTreeMap::new()
    }

    /// **Each run of a form is charged its operands** (decision #210). A form is decoded once and
    /// may be drawn many times, and each run reads its operands again: one `TJ` of a million
    /// numbers drawn half a million times is half a trillion reads. Here a form of two operations
    /// is drawn three times within 250: at a cost of 50 the three runs are charged 150, and at 100
    /// the third run passes the allowance.
    #[test]
    fn each_run_of_a_form_is_charged_its_operands() {
        use crate::form_xobjects::{Form, Lookup};
        for (cost, reads) in [(50, true), (100, false)] {
            let form = std::sync::Arc::new(Form {
                operations: ops("q Q"),
                cost,
                matrix: Matrix::IDENTITY,
                fonts: BTreeMap::new(),
                xobjects: BTreeMap::new(),
                layer: None,
                layers: BTreeMap::new(),
                bbox: None,
                plain_states: Default::default(),
                colour_spaces: Default::default(),
            });
            let resolve = move |_| Ok(Lookup::Form(std::sync::Arc::clone(&form)));
            let fonts = no_fonts();
            let names = BTreeMap::from([("Fm".to_string(), (9, 0))]);
            let mut i = Interpreter::new(&fonts)
                .with_xobjects(names)
                .with_forms(&resolve, 250);
            let outcome = i.run(&ops("/Fm Do /Fm Do /Fm Do"));
            assert_eq!(outcome.is_ok(), reads, "{cost}: {outcome:?}");
            assert_eq!(i.ops_exhausted, !reads, "{cost}");
            if reads {
                assert_eq!(i.ops_run, 3 * cost, "what the document is charged");
            }
        }
    }

    #[test]
    fn an_unknown_operator_is_refused_by_name() {
        // The table's own answer first: a token outside PDF 32000-1 Table A.1 resolves to
        // nothing, and the interpreter turns that into a hard error rather than a skip.
        assert_eq!(crate::ops::Operator::from_token("UnknownOp"), None);

        let fonts = no_fonts();
        let mut i = Interpreter::new(&fonts);
        let e = i.run(&ops("q 1 0 0 1 0 0 cm UnknownOp Q")).unwrap_err();
        assert_eq!(e.code(), "unsupported");
        assert!(
            e.to_string().contains("UnknownOp"),
            "the error must name the token: {e}"
        );
        assert!(
            i.shown.is_empty(),
            "no partial output may survive a fail-closed parse"
        );
    }

    /// **A NaN path coordinate is sorted, not a panic.** Nine `1e38` scalings overflow the CTM to
    /// infinity, and a point at the origin then maps to `0 × ∞`, NaN on both axes. The rectangle
    /// test sorted those with `partial_cmp(..).expect(..)`, and under the release profile's
    /// `panic = "abort"` one page ended the process.
    #[test]
    fn a_nan_path_coordinate_is_not_a_panic() {
        let scale = format!("1{}.0 0 0 1 0 0 cm ", "0".repeat(38));
        let fonts = no_fonts();
        let mut i = Interpreter::new(&fonts);
        i.run(&ops(&format!(
            "{}0 0 m 0 0 l 0 0 l 0 0 l S",
            scale.repeat(9)
        )))
        .expect("a path at a NaN point is still a path");
    }

    /// A usable font, so a test can actually reach the show-text path.
    ///
    /// `no_fonts()` cannot: `Tf` on an empty map fails first, with `missing_part`, which is
    /// correct behaviour and the wrong thing to be testing when the subject is an operator.
    fn one_font() -> BTreeMap<String, std::sync::Arc<Font>> {
        use crate::encoding::{BaseEncoding, SimpleEncoding};
        use crate::fonts::{Decoder, FontKind, WidthSource};
        use ethos_parser_core::GeometryAbsence;

        let mut m = BTreeMap::new();
        m.insert(
            "F1".to_string(),
            std::sync::Arc::new(Font {
                id: "F1".into(),
                kind: FontKind::Simple,
                decoder: Decoder::Simple(SimpleEncoding::new(
                    BaseEncoding::WinAnsi,
                    BTreeMap::new(),
                )),
                widths: WidthSource::Widths {
                    first_char: 32,
                    widths: vec![500.0; 95],
                    type3_scale_x: None,
                },
                builtin_encoding_assumed: None,
                ink: crate::fonts::FontInk::Absent(GeometryAbsence::NotReportedByReader),
                bold: false,
                italic: false,
                weight: None,
                fallback: Default::default(),
                euro: Vec::new(),
            }),
        );
        m
    }

    /// A composite font decoding through `tounicode`, with Identity-style CID widths of 500.
    ///
    /// Its code length is whatever that CMap's codespace makes `Font::split_codes` read.
    fn one_composite_font(tounicode: &[u8]) -> BTreeMap<String, std::sync::Arc<Font>> {
        use crate::fonts::{Decoder, FontKind, WidthSource};
        use ethos_parser_core::GeometryAbsence;

        let mut m = BTreeMap::new();
        m.insert(
            "F1".to_string(),
            std::sync::Arc::new(Font {
                id: "F1".into(),
                kind: FontKind::Composite,
                decoder: Decoder::ToUnicode(std::sync::Arc::new(
                    crate::cmap::ToUnicode::parse(tounicode).expect("test ToUnicode parses"),
                )),
                widths: WidthSource::Cid {
                    spans: BTreeMap::new(),
                    default: 500.0,
                },
                builtin_encoding_assumed: None,
                ink: crate::fonts::FontInk::Absent(GeometryAbsence::NotReportedByReader),
                bold: false,
                italic: false,
                weight: None,
                fallback: Default::default(),
                euro: Vec::new(),
            }),
        );
        m
    }

    // ---------------------------------------------------------------------------------------
    // Decision #213 — what a mode-7 run read and left costs
    // ---------------------------------------------------------------------------------------

    /// **A mode-7 run a paint reads and leaves costs an eighth of an operation** (decision #213),
    /// counted together, as the page's allowance pays for its shown text. Two runs share a cell
    /// with a small paint that misses them, so each such paint reads both: three paints read them
    /// six times, within an allowance of none, and four, eight times, are one operation past it. A
    /// paint spanning more cells than a record is listed in reads every run, here three: two such
    /// paints read, three are past. A run whose glyphs span that many is read by every paint: seven
    /// read it, eight are past. A paint that touches the two runs takes them, and a hundred read
    /// nothing after it. The failure this catches: a run read and left charged nothing, each
    /// paint's reads rounded down alone, or a run taken charged as one left.
    #[test]
    fn a_mode_7_run_read_and_left_is_charged() {
        let fonts = one_font();
        let two = "BT /F1 10 Tf 7 Tr 1 0 0 1 100 100 Tm (a) Tj 1 0 0 1 100 100 Tm (a) Tj \
                   1 0 0 1 500 700 Tm (a) Tj ET ";
        let wide = "BT 7 Tr /F1 800 Tf 1 0 0 1 100 100 Tm (a) Tj \
                    /F1 10 Tf 1 0 0 1 500 700 Tm (a) Tj ET ";
        for (runs, paint, paints, reads) in [
            (two, "120 120 1 1 re f ", 3, true),
            (two, "120 120 1 1 re f ", 4, false),
            (two, "150 150 300 300 re f ", 2, true),
            (two, "150 150 300 300 re f ", 3, false),
            (wide, "501 661 1 1 re f ", 7, true),
            (wide, "501 661 1 1 re f ", 8, false),
            (two, "100 100 10 10 re f ", 100, true),
        ] {
            let mut i = Interpreter::new(&fonts).with_forms(&no_form, 0);
            let outcome = i.run(&ops(&format!("{runs}{}", paint.repeat(paints))));
            assert_eq!(outcome.is_ok(), reads, "{paint}x{paints}: {outcome:?}");
            assert_eq!(i.ops_exhausted, !reads, "{paint}x{paints}");
            if reads {
                let taken = i.shown.iter().filter(|r| r.clips_paint).count();
                assert_eq!(taken, usize::from(paint.starts_with("100 ")) * 2, "{paint}");
            }
        }
    }

    // ---------------------------------------------------------------------------------------
    // Decision #211 — what shown text costs
    // ---------------------------------------------------------------------------------------

    /// What resolves forms for an interpreter given an allowance, and draws none.
    fn no_form(_: lopdf::ObjectId) -> Result<crate::form_xobjects::Lookup, EngineError> {
        Ok(crate::form_xobjects::Lookup::NotRun)
    }

    /// `one_font`'s font under the resource name `name`.
    fn one_font_named(name: &str) -> BTreeMap<String, std::sync::Arc<Font>> {
        let font = one_font().remove("F1").expect("one_font holds F1");
        BTreeMap::from([(name.to_string(), font)])
    }

    /// **A page's strings are charged to its allowance, 16 bytes an operation** (decision #211).
    /// A string is one operand however long, so its operand count says nothing of it. Charged
    /// before a code is split from it, the font name its run carries included: at an allowance of
    /// 10, 173 bytes and `F1` are 175, ten operations, and read; 174 and `F1` are eleven.
    ///
    /// The failure this catches: a string charged nothing, or its font's name left out.
    #[test]
    fn a_pages_strings_are_charged_to_its_allowance() {
        let fonts = one_font();
        for (bytes, reads) in [(173, true), (174, false)] {
            let mut i = Interpreter::new(&fonts).with_forms(&no_form, 10);
            let content = format!("BT /F1 10 Tf ({}) Tj ET", "a".repeat(bytes));
            let outcome = i.run(&ops(&content));
            assert_eq!(outcome.is_ok(), reads, "{bytes}: {outcome:?}");
            assert_eq!(i.ops_exhausted, !reads, "{bytes}");
            if reads {
                assert_eq!(i.ops_run, 10, "what the document is charged");
            } else {
                assert_eq!(
                    i.shown_bytes, 176,
                    "the string's 174 bytes and F1, charged whole"
                );
            }
        }
    }

    /// **A string set a glyph a run costs an operation for each of its bytes** (decision #211), as
    /// many as the runs it can make, each a run as a `Tj` is and each carrying the font's name.
    /// Ten bytes under `Tc` of an em are ten runs, and with their bytes and names eleven
    /// operations, past an allowance of 10; at ordinary spacing the same string is one run, and
    /// its 12 bytes cost nothing.
    ///
    /// The failure this catches: a glyph set apart charged as a byte of one run.
    #[test]
    fn a_string_set_a_glyph_a_run_is_charged_each_byte() {
        let fonts = one_font();
        for (spacing, reads) in [(0, true), (10, false)] {
            let mut i = Interpreter::new(&fonts).with_forms(&no_form, 10);
            let content = format!("BT /F1 10 Tf {spacing} Tc (aaaaaaaaaa) Tj ET");
            let outcome = i.run(&ops(&content));
            assert_eq!(outcome.is_ok(), reads, "Tc {spacing}: {outcome:?}");
            assert_eq!(i.ops_exhausted, !reads, "Tc {spacing}");
        }
    }

    /// **Each run is charged the font name it carries** (decision #211): a run copies its font's
    /// resource name, and a document makes a name as long as it likes. One byte shown in a font
    /// named with 159 bytes is 160 bytes, ten operations: one run reads within an allowance of
    /// 15, and a second is past it.
    ///
    /// The failure this catches: a name charged once for the page, or not at all.
    #[test]
    fn each_run_is_charged_the_font_name_it_carries() {
        let name = "N".repeat(159);
        let fonts = one_font_named(&name);
        for (runs, reads) in [(1, true), (2, false)] {
            let mut i = Interpreter::new(&fonts).with_forms(&no_form, 15);
            let content = format!("BT /{name} 10 Tf {} ET", "(a) Tj ".repeat(runs));
            let outcome = i.run(&ops(&content));
            assert_eq!(outcome.is_ok(), reads, "{runs}: {outcome:?}");
        }
    }

    /// A `ToUnicode` CMap mapping the one-byte code `A` to `n` characters.
    fn expanding(n: usize) -> Vec<u8> {
        format!(
            "1 begincodespacerange <00> <FF> endcodespacerange \
             1 beginbfchar <41> <{}> endbfchar",
            "0041".repeat(n)
        )
        .into_bytes()
    }

    /// **A code's text stops growing exactly where its charge would be refused** (decision #211).
    /// At an allowance of 10, `(A)` in `F1` is 3 bytes charged before the code is decoded; 173
    /// characters make 175 bytes, ten operations, and read, and 174 make 176, eleven, and are
    /// refused as they are decoded, charged only those 3. The bytes short of an operation count
    /// toward what is left.
    ///
    /// The failure this catches: text refused while its charge still fits, or let past where its
    /// charge would be refused.
    #[test]
    fn a_codes_text_stops_growing_exactly_where_its_charge_would_be_refused() {
        for (chars, reads) in [(173, true), (174, false)] {
            let fonts = one_composite_font(&expanding(chars));
            let mut i = Interpreter::new(&fonts).with_forms(&no_form, 10);
            let outcome = i.run(&ops("BT /F1 10 Tf (A) Tj ET"));
            assert_eq!(outcome.is_ok(), reads, "{chars}: {outcome:?}");
            if reads {
                assert_eq!(i.ops_run, 10, "175 bytes, 16 an operation");
            } else {
                assert!(i.ops_exhausted, "{chars}");
                assert_eq!(i.shown_bytes, 3, "refused as it is decoded");
            }
        }
    }

    /// **Text a code decodes to past its string's bytes is charged too** (decision #211): a
    /// `ToUnicode` destination is as long as a document makes it. One byte read as 100
    /// characters, with `F1`, is 102 bytes shown: six operations.
    ///
    /// The failure this catches: a page charged its strings and not what they decode to.
    #[test]
    fn text_a_code_decodes_to_is_charged_past_its_strings_bytes() {
        let fonts = one_composite_font(&expanding(100));
        let mut i = Interpreter::new(&fonts).with_forms(&no_form, 10);
        i.run(&ops("BT /F1 10 Tf (A) Tj ET"))
            .expect("within the allowance");
        assert_eq!(i.shown.len(), 1);
        assert_eq!(i.shown[0].text, "A".repeat(100));
        assert_eq!(i.ops_run, 6, "102 bytes, 16 an operation");
    }

    /// **A code's text stops growing where the page's allowance ends** (decision #211), before it
    /// is charged: a destination of 32,000 characters read for each of a string's codes would
    /// build a string thousands of times the file. At an allowance of 5, a code read as 100
    /// characters is past the 93 bytes it may still show, and is refused as it is decoded, charged
    /// only its string's byte and its font's name.
    ///
    /// The failure this catches: text built whole and only then charged.
    #[test]
    fn a_codes_text_stops_growing_where_the_allowance_ends() {
        let fonts = one_composite_font(&expanding(100));
        let mut i = Interpreter::new(&fonts).with_forms(&no_form, 5);
        let e = i
            .run(&ops("BT /F1 10 Tf (A) Tj ET"))
            .expect_err("past the allowance");
        assert!(i.ops_exhausted, "{e}");
        assert_eq!(
            i.shown_bytes, 3,
            "what was charged before the code was decoded"
        );
    }

    /// **The text a page keeps is charged to the document's budget as it is shown** (decision
    /// #211): each run one, and one for each 64 bytes of the codes, text and font name runs carry,
    /// so one page never keeps more than the document may. A run of one byte in a font named with
    /// 640 bytes is 642 bytes: 5,900 such runs are 65,084, within what a document of no bytes may
    /// keep, and 6,000 are 66,187, past it.
    ///
    /// The failure this catches: runs, or the bytes they carry, left uncounted, or what is owed
    /// at the page's end never charged.
    #[test]
    fn the_text_a_page_keeps_is_charged_as_it_is_shown() {
        let name = "N".repeat(640);
        let fonts = one_font_named(&name);
        for (runs, reads) in [(5_900, true), (6_000, false)] {
            let budget = crate::budget::ContentBudget::for_file(0);
            let mut i = Interpreter::new(&fonts).with_kept(&budget, 0);
            let content = format!("BT /{name} 10 Tf {} ET", "(a) Tj ".repeat(runs));
            let outcome = i.run(&ops(&content));
            assert_eq!(outcome.is_ok(), reads, "{runs}: {outcome:?}");
            if reads {
                assert_eq!(budget.kept_so_far(), 65_084);
                assert_eq!(
                    i.kept_settled, 65_084,
                    "what reading the page again is not charged again"
                );
            } else {
                let e = outcome.expect_err("refused");
                assert!(
                    matches!(&e, EngineError::ResourceLimit { limit, .. }
                        if limit.starts_with("text runs, image placements, annotations and form fields")),
                    "{e}"
                );
            }
        }
    }

    /// **Short strings are charged together, 16 bytes an operation** (decision #211): a string of
    /// one byte in a font named `F` is two bytes, nothing on its own, and 24 of them are 48 bytes,
    /// three operations.
    ///
    /// The failure this catches: each string's bytes rounded down on their own, so a page of short
    /// strings costs nothing however many it shows.
    #[test]
    fn short_strings_are_charged_together() {
        let fonts = one_font_named("F");
        let mut i = Interpreter::new(&fonts).with_forms(&no_form, 10);
        let content = format!("BT /F 10 Tf {} ET", "(a) Tj ".repeat(24));
        i.run(&ops(&content)).expect("within the allowance");
        assert_eq!(i.ops_run, 3, "48 bytes together");
    }

    /// **A font's own text for a code stops growing where the page's allowance ends** (decisions
    /// #43 and #211), as a declared map's does: a glyph name by rule may be as long as a document
    /// makes it. At an allowance of 5, a code the font's map leaves unmapped and the font names 100
    /// characters is past the 93 bytes it may still show, and is refused as it is decoded.
    ///
    /// The failure this catches: the font's own text built whole and only then charged.
    #[test]
    fn a_fonts_own_text_for_a_code_stops_growing_where_the_allowance_ends() {
        let unmapped = b"1 begincodespacerange <00> <FF> endcodespacerange \
                         1 beginbfchar <42> <0042> endbfchar";
        let mut font = (*one_composite_font(unmapped)["F1"]).clone();
        font.fallback = std::sync::Arc::new(BTreeMap::from([(0x41, "A".repeat(100))]));
        let fonts = BTreeMap::from([("F1".to_string(), std::sync::Arc::new(font))]);

        let mut read = Interpreter::new(&fonts).with_forms(&no_form, 10);
        read.run(&ops("BT /F1 10 Tf (A) Tj ET"))
            .expect("within an allowance of 10");
        assert_eq!(read.shown[0].text, "A".repeat(100), "the font's own text");

        let mut i = Interpreter::new(&fonts).with_forms(&no_form, 5);
        let e = i
            .run(&ops("BT /F1 10 Tf (A) Tj ET"))
            .expect_err("past the allowance");
        assert!(i.ops_exhausted, "{e}");
        assert_eq!(
            i.shown_bytes, 3,
            "what was charged before the code was decoded"
        );
    }

    /// **A string set a glyph a run keeps each glyph a run** (decision #211), each carrying the
    /// font's name. Ten glyphs under `Tc` of an em, in a font named with 640 bytes, are ten runs
    /// and 6,420 bytes of codes, text and names: 110.
    ///
    /// The failure this catches: the runs a string is set into kept as one, or their names once.
    #[test]
    fn a_string_set_a_glyph_a_run_keeps_each_glyph() {
        let name = "N".repeat(640);
        let fonts = one_font_named(&name);
        let budget = crate::budget::ContentBudget::for_file(0);
        let mut i = Interpreter::new(&fonts).with_kept(&budget, 0);
        i.run(&ops(&format!("BT /{name} 10 Tf 10 Tc (aaaaaaaaaa) Tj ET")))
            .expect("reads");
        assert_eq!(budget.kept_so_far(), 110);
    }

    /// **What a page keeps is charged before its end** (decision #211), each time it owes 4,096,
    /// so one page stops near the ceiling instead of holding all it shows first. 70,000 runs of
    /// one byte in `F1` would keep 74,375, past the 65,536 a file of no bytes may keep: the page
    /// is refused having been charged no more than the ceiling and what it owed.
    ///
    /// The failure this catches: what a page owes charged only at its end.
    #[test]
    fn what_a_page_keeps_is_charged_before_its_end() {
        let fonts = one_font();
        let budget = crate::budget::ContentBudget::for_file(0);
        let mut i = Interpreter::new(&fonts).with_kept(&budget, 0);
        let content = format!("BT /F1 10 Tf {} ET", "(a) Tj ".repeat(70_000));
        i.run(&ops(&content)).expect_err("past what it may keep");
        let (free, chunk) = (
            crate::budget::FREE_KEPT_TEXT,
            crate::budget::KEPT_CHUNK as u64,
        );
        let charged = budget.kept_so_far();
        assert!((free..=free + chunk + 2).contains(&charged), "{charged}");
    }

    /// **A space a `TJ` writes between its strings is charged as text it shows and keeps**
    /// (decision #211): it grows a run already counted, and a number costs an eighth of an
    /// operation. `(a)` in `F1` is three bytes shown, and with 172 spaces 175, ten operations,
    /// within an allowance of 10; 173 are past it. Kept, each space is eight bytes of a run's: 800
    /// and the run's four bytes are 100, and the run one.
    ///
    /// The failure this catches: spaces charged nothing, so one string and a long array of
    /// numbers keep text the file does not bound.
    #[test]
    fn a_space_a_tj_writes_is_charged_as_text_shown_and_kept() {
        let fonts = one_font();
        let array = |spaces: usize| format!("BT /F1 10 Tf [(a){}] TJ ET", " -999".repeat(spaces));
        for (spaces, reads) in [(172, true), (173, false)] {
            let mut i = Interpreter::new(&fonts).with_forms(&no_form, 10);
            let outcome = i.run(&ops(&array(spaces)));
            assert_eq!(outcome.is_ok(), reads, "{spaces}: {outcome:?}");
            assert_eq!(i.ops_exhausted, !reads, "{spaces}");
        }

        let budget = crate::budget::ContentBudget::for_file(0);
        let mut i = Interpreter::new(&fonts).with_kept(&budget, 0);
        i.run(&ops(&array(800))).expect("reads");
        assert_eq!(i.shown[0].text.len(), 801, "the spaces are written");
        assert_eq!(budget.kept_so_far(), 101);
    }

    // ---------------------------------------------------------------------------------------
    // v1-S1 — path capture
    // ---------------------------------------------------------------------------------------

    #[test]
    fn a_painted_rectangle_is_captured_in_user_space() {
        let fonts = no_fonts();
        let mut i = Interpreter::new(&fonts);
        i.run(&ops("40 80 100 40 re S")).unwrap();

        assert_eq!(i.rects.len(), 1);
        let r = i.rects[0];
        assert!(approx_eq(r.x0, 40.0) && approx_eq(r.y0, 80.0));
        assert!(approx_eq(r.x1, 140.0) && approx_eq(r.y1, 120.0));
    }

    /// **A painted path says whether it drew more than rectangles and axis-aligned lines**
    /// (decision #95): a rectangle, by `re` or by its four corners, and a line along an axis are
    /// not shaped; a curve, a slant, a polygon, a rectangle under a rotated CTM and a curve before a
    /// `re` in one path are. A path ended with `n` leaves nothing for the next path to inherit.
    #[test]
    fn a_painted_path_says_whether_it_is_shaped() {
        let fonts = no_fonts();
        let shaped = |content: &str| {
            let mut i = Interpreter::new(&fonts);
            i.run(&ops(content)).unwrap();
            i.painted.iter().map(|&(_, s)| s).collect::<Vec<_>>()
        };
        assert_eq!(shaped("40 80 100 40 re f"), [false]);
        assert_eq!(shaped("40 80 m 140 80 l 140 120 l 40 120 l h f"), [false]);
        assert_eq!(
            shaped("40 80 m 40 80 l 140 80 l 140 80 l 140 120 l 140 120 l 40 120 l 40 120 l h f"),
            [false],
            "every corner named twice"
        );
        assert_eq!(shaped("40 80 m 140 80 l S"), [false]);
        assert_eq!(shaped("40 80 m 50 90 60 90 70 80 c f"), [true]);
        assert_eq!(shaped("40 80 m 140 120 l S"), [true]);
        assert_eq!(shaped("40 80 m 140 80 l 90 120 l h f"), [true]);
        assert_eq!(
            shaped("40 80 m 140 80 l 140 100 l 60 100 l 60 120 l 40 120 l h f"),
            [true],
            "an L of axis-aligned edges"
        );
        assert_eq!(
            shaped("q 0.7 0.7 -0.7 0.7 0 0 cm 40 80 100 40 re f Q"),
            [true]
        );
        assert_eq!(
            shaped("40 80 m 50 90 60 90 70 80 c 10 10 20 20 re f"),
            [true]
        );
        assert_eq!(
            shaped("40 80 m 50 90 60 90 70 80 c n 40 80 100 40 re f"),
            [false]
        );
        assert_eq!(
            shaped("40 80 m 50 90 60 90 70 80 c 10 10 m 20 10 l n 40 80 100 40 re f"),
            [false],
            "a path ended with n, its curve already read"
        );
        assert_eq!(
            shaped("40 80 100 40 re f 40 80 m 140 120 l S"),
            [false, true]
        );
        assert_eq!(
            shaped("40 80 m 140 120 l S 40 80 100 40 re f"),
            [true, false]
        );
    }

    /// **A stroked line carries its points and the stroke colour it was painted in**
    /// (`point-labels-v1`): every point a line or a curve ends at, in user space; the colour `RG`
    /// set, `Q` restoring the one `q` saved; nothing where the path was filled alone, ended with `n`
    /// or made a clip.
    #[test]
    fn a_stroked_line_carries_its_points_and_its_stroke_colour() {
        let fonts = no_fonts();
        let mut i = Interpreter::new(&fonts);
        i.run(&ops(
            "0.2 0.4 0.6 RG 10 10 m 20 30 l 30 20 40 25 50 40 c S \
             q 1 0 0 RG 0 0 m 5 5 l S Q 60 60 m 70 70 l S \
             0 0 m 9 9 l f 0 0 m 9 9 l n 0 0 m 9 9 l W n",
        ))
        .unwrap();
        let rgb = Fill {
            components: [200, 400, 600, 0],
            count: 3,
        };
        let red = Fill {
            components: [1000, 0, 0, 0],
            count: 3,
        };
        let lines: Vec<(Vec<(f64, f64)>, Fill)> = i
            .polylines
            .iter()
            .map(|p| (p.points.clone(), p.stroke))
            .collect();
        assert_eq!(
            lines,
            vec![
                (vec![(10.0, 10.0), (20.0, 30.0), (50.0, 40.0)], rgb),
                (vec![(0.0, 0.0), (5.0, 5.0)], red),
                (vec![(60.0, 60.0), (70.0, 70.0)], rgb),
            ]
        );
    }

    /// **A small filled shape near square is a mark** (`point-labels-v1`), with its fill colour —
    /// a dot drawn with curves as a square one is — and a shape too large, too small, too long or
    /// only stroked is none.
    #[test]
    fn a_small_filled_shape_is_a_mark() {
        let fonts = no_fonts();
        let mut i = Interpreter::new(&fonts);
        i.run(&ops(
            "0 0 1 rg 10 10 4 4 re f 20 20 m 24 20 l 24 24 l 20 24 l h f \
             30 30 m 34 30 34 34 30 34 c f 40 40 16 16 re f 60 60 0.5 0.5 re f \
             70 70 4 2 re f 80 80 4 4 re S",
        ))
        .unwrap();
        let blue = Fill {
            components: [0, 0, 1000, 0],
            count: 3,
        };
        let marks: Vec<(i64, i64, Fill)> = i
            .marks
            .iter()
            .map(|m| (m.rect.x0 as i64, m.rect.y0 as i64, m.fill))
            .collect();
        assert_eq!(marks, vec![(10, 10, blue), (20, 20, blue), (30, 30, blue)]);
    }

    #[test]
    fn a_filled_rectangle_carries_the_fill_it_was_painted_in() {
        let fonts = no_fonts();
        let mut i = Interpreter::new(&fonts);
        i.run(&ops(
            "0 0 10 10 re f 0.2 0.4 0.6 rg 20 0 10 10 re f q 1 g 40 0 10 10 re f Q 60 0 10 10 re B \
             80 0 10 10 re S",
        ))
        .unwrap();

        let fills: Vec<Fill> = i.filled.iter().map(|f| f.fill).collect();
        let rgb = Fill {
            components: [200, 400, 600, 0],
            count: 3,
        };
        let white = Fill {
            components: [1000, 0, 0, 0],
            count: 1,
        };
        // Black until set; `Q` restores the colour `q` saved; a stroke alone paints no bar.
        assert_eq!(fills, vec![Fill::BLACK, rgb, white, rgb]);
        assert_eq!(
            i.rects.len(),
            5,
            "every painted rectangle is still a ruled-table rectangle"
        );
        assert!(white.is_white() && !rgb.is_white());
    }

    /// **A rectangle drawn with each corner named twice is a bar, and no ruling**
    /// (`bar-labels-v2`): a producer's rounded corner of radius nought names every corner twice.
    /// Filled, it is a bar the chart rule reads; stroked, or not a rectangle, it is nothing new;
    /// and the ruled rule reads exactly the rectangles it read before.
    #[test]
    fn a_rectangle_drawn_with_its_corners_twice_is_a_bar_only() {
        let fonts = no_fonts();
        let mut i = Interpreter::new(&fonts);
        i.run(&ops(
            "0.5 g 0 0 m 24 0 l 24 0 l 24 59 l 24 59 l 0 59 l 0 59 l 0 0 l 0 0 l h f \
             40 0 m 64 0 l 64 0 l 64 30 l 64 30 l 40 30 l 40 30 l 40 0 l 40 0 l h S \
             80 0 m 90 0 l 90 0 l 90 10 l 90 10 l 85 15 l 80 10 l 80 0 l h f",
        ))
        .unwrap();
        let bars: Vec<(f64, f64, f64, f64)> = i
            .filled_repeated
            .iter()
            .map(|f| (f.rect.x0, f.rect.y0, f.rect.x1, f.rect.y1))
            .collect();
        assert_eq!(bars, vec![(0.0, 0.0, 24.0, 59.0)]);
        assert!(i.filled.is_empty(), "{:?}", i.filled);
        assert!(i.rects.is_empty(), "{:?}", i.rects);
    }

    /// **A bar drawn with its ends rounded is a rounded bar, for the chart rule alone** (decision
    /// #88): a pill — two straight sides, each end two curves — filled, is read as its box. A
    /// circle draws no straight side, and a shape of straight sides alone no curve; a shape with a
    /// side on a slant, or a point inside its box, is no bar; a pill only stroked is not filled, nor by the fill that follows it; and the ruled
    /// rule reads exactly the rectangles it read before.
    #[test]
    fn a_bar_with_rounded_ends_is_a_rounded_bar_only() {
        let fonts = no_fonts();
        let mut i = Interpreter::new(&fonts);
        i.run(&ops(
            "0.5 g 10 0 m 50 0 l 55.5 0 60 4.5 60 10 c 60 15.5 55.5 20 50 20 c 10 20 l \
             4.5 20 0 15.5 0 10 c 0 4.5 4.5 0 10 0 c h f \
             100 0 m 105.5 0 110 4.5 110 10 c 110 15.5 105.5 20 100 20 c 94.5 20 90 15.5 90 10 c \
             90 4.5 94.5 0 100 0 c h f \
             205 0 m 240 0 l 245.5 0 250 4.5 250 10 c 250 15.5 245.5 20 240 20 c 200 20 l \
             205 0 l h f \
             310 0 m 350 0 l 355.5 0 360 4.5 360 10 c 360 15.5 355.5 20 350 20 c 330 20 l \
             330 15 l 320 15 l 320 20 l 310 20 l 304.5 20 300 15.5 300 10 c \
             300 4.5 304.5 0 310 0 c h f \
             410 0 m 450 0 l 455.5 0 460 4.5 460 10 c 460 15.5 455.5 20 450 20 c 410 20 l \
             404.5 20 400 15.5 400 10 c 400 4.5 404.5 0 410 0 c h S 500 0 m 520 0 l 510 15 l h f \
             0 30 m 30 30 l 60 30 l 60 50 l 0 50 l h f",
        ))
        .unwrap();
        let bars: Vec<(f64, f64, f64, f64)> = i
            .filled_rounded
            .iter()
            .map(|f| (f.rect.x0, f.rect.y0, f.rect.x1, f.rect.y1))
            .collect();
        assert_eq!(bars, vec![(0.0, 0.0, 60.0, 20.0)]);
        assert!(i.filled.is_empty() && i.filled_repeated.is_empty());
        assert!(i.rects.is_empty(), "{:?}", i.rects);
    }

    /// **A straight line stroked a point wide or more is a bar the width of its stroke** (decision
    /// #105): a round or square cap reaches half a width past each end, a butt cap none, and the
    /// width is measured through the CTM. A dashed line, a line under a point wide, a line on a
    /// slant and a line only filled are none; and every straight line is still the segment the
    /// ruled rules read.
    #[test]
    fn a_line_stroked_wide_is_a_bar() {
        let fonts = no_fonts();
        let mut i = Interpreter::new(&fonts);
        i.run(&ops("0.2 0.4 0.6 RG 28 w 1 J 100 100 m 100 200 l S \
             10 w 0 J 300 100 m 400 100 l S \
             2 J 300 300 m 400 300 l S \
             q 2 0 0 2 0 0 cm 5 w 0 J 250 10 m 250 50 l S Q \
             q 2 0 0 1 0 0 cm 5 w 0 J 300 400 m 300 450 l S Q \
             [3 2] 0 d 500 100 m 500 200 l S [] 0 d \
             0.5 w 600 100 m 600 200 l S \
             10 w 700 100 m 750 150 l S \
             800 100 m 800 200 l f"))
            .unwrap();
        let bars: Vec<((f64, f64, f64, f64), bool)> = i
            .stroked
            .iter()
            .map(|(f, round)| ((f.rect.x0, f.rect.y0, f.rect.x1, f.rect.y1), *round))
            .collect();
        assert_eq!(
            bars,
            vec![
                ((86.0, 86.0, 114.0, 214.0), true),
                ((300.0, 95.0, 400.0, 105.0), false),
                ((295.0, 295.0, 405.0, 305.0), false),
                ((495.0, 20.0, 505.0, 100.0), false),
                ((595.0, 400.0, 605.0, 450.0), false),
            ]
        );
        let blue = crate::text_state::Fill {
            components: [200, 400, 600, 0],
            count: 3,
        };
        assert!(i.stroked.iter().all(|(f, _)| f.fill == blue));
        assert_eq!(i.segments.len(), 8, "{:?}", i.segments);
    }

    /// **What the page clips away is marked** (decision #105): a run whose origin lies outside a
    /// clip that is one rectangle by more than a point — each glyph of a string spread under wide
    /// character spacing by its own origin — and a path whose middle does, are no chart's: such a
    /// fill is no bar and no mark, such a line no polyline and no stroked bar. Clips intersect and
    /// `Q` restores the clip; a clip of any other shape, or a rectangle with another subpath,
    /// leaves it as it was.
    #[test]
    fn what_the_page_clips_away_is_marked() {
        let fonts = one_font();
        let mut i = Interpreter::new(&fonts);
        i.run(&ops(
            "q 0 0 100 100 re W n \
             BT /F1 10 Tf 50 50 Td (A) Tj ET \
             BT /F1 10 Tf 100.5 50 Td (B) Tj ET \
             BT /F1 10 Tf 101.5 50 Td (C) Tj ET \
             1 0 0 rg 10 10 20 20 re f 40 40 5 5 re f 200 200 20 20 re f 150 10 5 5 re f \
             BT /F1 10 Tf 10 Tc 90 30 Td (IJ) Tj 0 Tc ET \
             10 80 m 20 90 l 30 80 l S 150 150 m 160 160 l 170 150 l S \
             20 w 50 50 m 50 90 l S 150 50 m 150 90 l S 1 w \
             q 50 0 100 100 re W n BT /F1 10 Tf 20 50 Td (D) Tj ET \
             BT /F1 10 Tf 120 50 Td (K) Tj ET Q \
             BT /F1 10 Tf 20 50 Td (E) Tj ET Q \
             BT /F1 10 Tf 150 50 Td (F) Tj ET \
             q 0 0 m 100 0 l 50 100 l h W n BT /F1 10 Tf 150 50 Td (G) Tj ET Q \
             q 0 0 100 100 re 200 200 m 210 200 l W n BT /F1 10 Tf 150 50 Td (H) Tj ET Q",
        ))
        .unwrap();
        let away: Vec<(&str, bool)> = i
            .shown
            .iter()
            .map(|s| (s.text.as_str(), s.clipped))
            .collect();
        assert_eq!(
            away,
            vec![
                ("A", false),
                ("B", false),
                ("C", true),
                ("I", false),
                ("J", true),
                ("D", true),
                ("K", true),
                ("E", false),
                ("F", false),
                ("G", false),
                ("H", false),
            ]
        );
        let corner = |f: &FilledRect| (f.rect.x0, f.rect.y0);
        assert_eq!(
            i.filled.iter().map(corner).collect::<Vec<_>>(),
            vec![(10.0, 10.0), (40.0, 40.0)]
        );
        assert_eq!(
            i.marks.iter().map(corner).collect::<Vec<_>>(),
            vec![(40.0, 40.0)]
        );
        assert_eq!(i.rects.len(), 4, "the ruled rules read every rectangle");
        assert_eq!(i.polylines.len(), 2, "the bar inside is a line too");
        assert_eq!(i.polylines[0].points[0], (10.0, 80.0));
        assert_eq!(
            i.stroked
                .iter()
                .map(|(f, _)| (f.rect.x0, f.rect.y0))
                .collect::<Vec<_>>(),
            vec![(40.0, 50.0)]
        );
    }

    /// **A slice of a pie filled is a wedge** (decision #90): curves, and one point every other
    /// lies one distance from — drawn from the centre, or ending at it, or both. A circle has no
    /// such point;
    /// a slice only stroked is not filled, nor by the fill after it; a shape with a point off the
    /// circle, or with no curve, is none.
    #[test]
    fn a_slice_filled_is_a_wedge() {
        let fonts = no_fonts();
        let mut i = Interpreter::new(&fonts);
        i.run(&ops(
            "1 0 0 rg 100 100 m 150 100 l 150 127.6 127.6 150 100 150 c h f \
             250 100 m 250 127.6 227.6 150 200 150 c 200 100 l h f \
             450 100 m 450 127.6 427.6 150 400 150 c 372.4 150 350 127.6 350 100 c \
             350 72.4 372.4 50 400 50 c 427.6 50 450 72.4 450 100 c h f \
             500 100 m 550 100 l 550 127.6 527.6 150 500 150 c h S 0 0 1 1 re f \
             600 100 m 650 100 l 650 127.6 627.6 150 600 150 c 620 120 l h f \
             700 100 m 750 100 l 700 150 l h f \
             800 100 m 850 100 l 850 127.6 827.6 150 800 150 c 800 100 l h f",
        ))
        .unwrap();
        let wedges: Vec<Slice> = i.wedges.iter().map(|w| (w.centre, w.rim.clone())).collect();
        assert_eq!(
            wedges,
            vec![
                ((100.0, 100.0), vec![(150.0, 100.0), (100.0, 150.0)]),
                ((200.0, 100.0), vec![(250.0, 100.0), (200.0, 150.0)]),
                ((800.0, 100.0), vec![(850.0, 100.0), (800.0, 150.0)]),
            ]
        );
        assert!(i
            .wedges
            .iter()
            .all(|w| w.fill.components == [1000, 0, 0, 0]));
    }

    #[test]
    fn only_a_white_fill_alone_is_white() {
        let fonts = no_fonts();
        let mut i = Interpreter::new(&fonts);
        i.run(&ops(
            "1 g 0 0 10 10 re f 20 0 10 10 re B 0.5 g 40 0 10 10 re f 1 g 60 0 10 10 re S \
             1 1 1 rg 80 0 10 10 re f*",
        ))
        .unwrap();
        // White filled alone, twice; filled and stroked, grey, or stroked alone draws a line.
        let xs: Vec<f64> = i.white.iter().map(|r| r.x0).collect();
        assert_eq!(xs, vec![0.0, 80.0]);
        assert_eq!(i.rects.len(), 5);
    }

    #[test]
    fn a_fill_over_paint_of_its_own_colour_is_inset() {
        let fonts = no_fonts();
        let mut i = Interpreter::new(&fonts);
        i.run(&ops(
            "0.5 g 0 0 100 100 re f 10 10 20 20 re f 60 60 10 10 re B 0.2 g 40 40 20 20 re f \
             0.5 g 45 45 5 5 re f 1 g 200 0 50 50 re f 210 10 10 10 re f 0.5 g 500 0 10 10 re f",
        ))
        .unwrap();
        // Grey over grey and white over white; not stroked, not another colour, not grey over the
        // darker square laid on the grey, not over the page.
        let xs: Vec<f64> = i.inset.iter().map(|r| r.x0).collect();
        assert_eq!(xs, vec![10.0, 210.0]);
    }

    /// **A fill is inset where reading every earlier fill back to front for the last that contains
    /// it said so**: fills a two-hundredth of a point apart, so containment's tolerance of a
    /// hundredth is met and missed, in three greys and white.
    #[test]
    fn a_fill_is_inset_as_reading_every_earlier_fill_said() {
        let fonts = no_fonts();
        let mut seed = 0x2545_f491_4f6c_dd1d_u64;
        let mut next = |bound: u64| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed % bound
        };
        let mut insets = 0;
        for _ in 0..100 {
            let mut src = String::new();
            for _ in 0..60 {
                let grey = [0.2, 0.5, 0.8, 1.0][next(4) as usize];
                let (x, y) = (next(8) as f64 * 0.005, next(8) as f64 * 0.005);
                let (w, h) = (1.0 + next(8) as f64 * 0.005, 1.0 + next(8) as f64 * 0.005);
                src += &format!("{grey} g {x:.3} {y:.3} {w:.3} {h:.3} re f ");
            }
            let mut i = Interpreter::new(&fonts);
            i.run(&ops(&src)).unwrap();
            let read: Vec<PathRect> = (0..i.filled.len())
                .filter(|&k| {
                    let FilledRect { rect, fill } = i.filled[k];
                    let beneath = i.filled[..k].iter().rev().find(|f| f.rect.contains(&rect));
                    beneath.is_some_and(|b| {
                        b.fill.same(fill) || (b.fill.is_white() && fill.is_white())
                    })
                })
                .map(|k| i.filled[k].rect)
                .collect();
            assert_eq!(i.filled.len(), 60);
            assert_eq!(i.inset, read, "{src}");
            insets += read.len();
        }
        assert!(insets > 300 && insets < 5000, "{insets}");
    }

    #[test]
    fn a_fill_this_reader_cannot_read_matches_nothing() {
        let fonts = no_fonts();
        let mut i = Interpreter::new(&fonts);
        i.run(&ops("/P0 scn 0 0 10 10 re f /CS0 cs 0 0 10 10 re f"))
            .unwrap();
        assert!(i.filled.iter().all(|f| f.fill == Fill::UNKNOWN));
        assert!(!Fill::UNKNOWN.same(Fill::UNKNOWN));
        assert!(Fill::BLACK.same(Fill::BLACK));
    }

    #[test]
    fn an_unpainted_path_draws_no_ruling_line() {
        // `n` ends the path without painting. Nothing reached the page, so nothing is evidence
        // of a rule — this is also how a clip-only path ends.
        let fonts = no_fonts();
        let mut i = Interpreter::new(&fonts);
        i.run(&ops("40 80 100 40 re n")).unwrap();
        assert!(i.rects.is_empty(), "an unpainted path is not a ruling line");
    }

    #[test]
    fn a_clip_path_is_not_a_ruling_line() {
        // Every document that clips to its margins would otherwise contain a one-cell table.
        let fonts = no_fonts();
        let mut i = Interpreter::new(&fonts);
        i.run(&ops("0 0 612 792 re W n")).unwrap();
        assert!(i.rects.is_empty());
    }

    #[test]
    fn a_rectangle_drawn_as_four_lines_is_captured() {
        // Real documents draw grids both ways. `m`/`l`/`h` closing back on itself is a rectangle
        // as much as `re` is.
        let fonts = no_fonts();
        let mut i = Interpreter::new(&fonts);
        i.run(&ops("40 80 m 140 80 l 140 120 l 40 120 l h S"))
            .unwrap();
        assert_eq!(i.rects.len(), 1, "got {:?}", i.rects);
        let r = i.rects[0];
        assert!(approx_eq(r.x0, 40.0) && approx_eq(r.x1, 140.0));
    }

    #[test]
    fn a_diagonal_is_never_turned_into_a_rectangle() {
        // The bounding box of a triangle is three edges the document did not draw.
        let fonts = no_fonts();
        let mut i = Interpreter::new(&fonts);
        i.run(&ops("40 80 m 140 120 l 40 120 l h S")).unwrap();
        assert!(i.rects.is_empty(), "got {:?}", i.rects);
    }

    /// **A rule a fill outlines as a polygon is the rectangle it outlines** (`ruled-rects-v14`,
    /// decision #113): a rule with bevelled ends along either axis is its box, its ends cut in by
    /// as much as three points or not at all; a frame drawn as one path of ten points is its four
    /// sides; and each reaches `rects` alone. Stroked, ended with `n` or made a clip, curved, more
    /// than three points thick, three points long or less, an end cut further in than that, a
    /// parallelogram, a polygon whose faces run one way, and a frame more than three points deep
    /// are none, and leave nothing for the next fill to paint.
    #[test]
    fn a_rule_a_fill_outlines_is_the_rectangle_it_outlines() {
        let fonts = no_fonts();
        let rects = |content: &str| {
            let mut i = Interpreter::new(&fonts);
            // A triangle filled after: it outlines no rule, and paints none left pending.
            i.run(&ops(&format!(
                "{content} 200 200 m 210 200 l 205 210 l h f"
            )))
            .unwrap();
            assert!(
                i.filled.is_empty() && i.filled_alone.is_empty(),
                "{content}"
            );
            i.rects
                .iter()
                .map(|r| [r.x0, r.y0, r.x1, r.y1].map(|v| (v * 100.0).round() as i64))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            rects("50 700 m 450 700 l 449.25 699.25 l 50.75 699.25 l h f"),
            [[5000, 69925, 45000, 70000]]
        );
        assert_eq!(
            rects("70 700 m 70 400 l 69.25 400.75 l 69.25 699.25 l h f"),
            [[6925, 40000, 7000, 70000]],
            "along y"
        );
        assert_eq!(
            rects("10 0 m 100 0 l 100 1 l 13 1 l 10 0 l f"),
            [[1000, 0, 10000, 100]],
            "one end square, the other cut in three points, the path closed by its corner"
        );
        assert_eq!(
            rects(
                "10 20 m 10 80 l 110 80 l 110 20 l 10 20 l \
                 11 21 l 109 21 l 109 79 l 11 79 l 11 21 l h f"
            ),
            [
                [1000, 2000, 11000, 2100],
                [1000, 7900, 11000, 8000],
                [1000, 2000, 1100, 8000],
                [10900, 2000, 11000, 8000]
            ]
        );
        for none in [
            "0 0 m 100 0 l 99 1 l 1 1 l h S",
            "0 0 m 100 0 l 99 1 l 1 1 l h n",
            "0 0 m 100 0 l 99 1 l 1 1 l h W f",
            "0 0 m 100 0 l 99 1 l 1 1 l 0.5 0.5 0 0.2 0 0 c h f",
            "0 0 m 100 0 l 99 4 l 1 4 l h f",
            "0 0 m 3 0 l 2.5 0.5 l 0.5 0.5 l h f",
            "0 0 m 100 0 l 90 1 l 10 1 l h f",
            "0 0 m 100 0 l 101 1 l 1 1 l h f",
            "0 0 m 100 0 l 1 1 l 99 1 l h f",
            "10 20 m 10 80 l 110 80 l 110 20 l 10 20 l 14 24 l 106 24 l 106 76 l 14 76 l 14 24 l h f",
        ] {
            assert_eq!(rects(none), Vec::<[i64; 4]>::new(), "{none}");
        }
    }

    #[test]
    fn a_curve_is_never_flattened_into_ruling_lines() {
        // Tessellating a Bezier would manufacture straight edges for a table drawn with curves —
        // the clearest possible case of inventing geometry (docs/history/09-V1-MILESTONES.md S1).
        let fonts = no_fonts();
        let mut i = Interpreter::new(&fonts);
        i.run(&ops("40 80 m 140 80 l 140 120 40 120 40 80 c h S"))
            .unwrap();
        assert!(i.rects.is_empty(), "got {:?}", i.rects);
    }

    #[test]
    fn a_rotated_ctm_drops_the_rectangle_rather_than_boxing_it() {
        // Under a 45-degree CTM a rectangle's image is a diamond, and its bounding box is four
        // edges nobody drew. Dropped, not approximated.
        let fonts = no_fonts();
        let mut i = Interpreter::new(&fonts);
        let c = std::f64::consts::FRAC_1_SQRT_2;
        i.run(&ops(&format!("{c} {c} -{c} {c} 0 0 cm 40 80 100 40 re S")))
            .unwrap();
        assert!(i.rects.is_empty(), "got {:?}", i.rects);
    }

    #[test]
    fn the_ctm_is_applied_to_captured_geometry() {
        // A scale-and-translate CTM keeps a rectangle a rectangle, so it is captured — in the
        // coordinates the page actually paints it at.
        let fonts = no_fonts();
        let mut i = Interpreter::new(&fonts);
        i.run(&ops("2 0 0 2 10 20 cm 40 80 100 40 re S")).unwrap();
        assert_eq!(i.rects.len(), 1);
        let r = i.rects[0];
        assert!(approx_eq(r.x0, 90.0), "got {r:?}");
        assert!(approx_eq(r.y0, 180.0), "got {r:?}");
        assert!(
            approx_eq(r.x1, 290.0) && approx_eq(r.y1, 260.0),
            "got {r:?}"
        );
    }

    #[test]
    fn a_refused_parse_discards_captured_geometry_too() {
        // The same fail-closed rule the shown runs are under (M7): nothing a refused parse
        // touched may survive to be read as a complete reading of the page.
        let fonts = no_fonts();
        let mut i = Interpreter::new(&fonts);
        let e = i
            .run(&ops("40 80 100 40 re S 0 0 10 10 re f UnknownOp"))
            .unwrap_err();
        assert_eq!(e.code(), "unsupported");
        assert!(i.rects.is_empty(), "geometry must go with the text");
        assert!(i.filled_alone.is_empty());
    }

    #[test]
    fn a_rectangle_filled_alone_is_kept_with_its_colour() {
        let fonts = no_fonts();
        let mut i = Interpreter::new(&fonts);
        i.run(&ops(
            "0.5 g 0 0 10 10 re f 20 0 10 10 re B 40 0 10 10 re S 1 0 0 rg 60 0 10 10 re f* \
             0.5 g 80 0 10 10 re F 100 0 10 10 re b",
        ))
        .unwrap();
        // Filled by `f`, `f*` and `F`; not filled and stroked, nor stroked alone.
        let kept: Vec<(f64, [i32; 4])> = i
            .filled_alone
            .iter()
            .map(|f| (f.rect.x0, f.fill.components))
            .collect();
        assert_eq!(
            kept,
            vec![
                (0.0, [500, 0, 0, 0]),
                (60.0, [1000, 0, 0, 0]),
                (80.0, [500, 0, 0, 0])
            ]
        );
        assert_eq!(i.rects.len(), 6, "and every one is still painted");
    }

    // ---------------------------------------------------------------------------------------
    // Per-code advances
    // ---------------------------------------------------------------------------------------

    /// One advance per code, summing to the total, in the total's space.
    #[test]
    fn per_code_advances_align_with_codes_and_sum_to_the_total() {
        let fonts = one_font();
        let mut i = Interpreter::new(&fonts);
        i.run(&ops("BT /F1 10 Tf 0 0 Td (AB) Tj ET")).unwrap();

        let sh = &i.shown[0];
        let per = sh
            .code_advances
            .as_ref()
            .expect("this font carries widths, so the advance is known");

        assert_eq!(per.len(), sh.codes.len(), "one entry per code");
        assert_eq!(per.len(), 2, "two codes were shown");

        // `one_font` gives every glyph 500/1000 em, so at 10pt each advances 5pt.
        for (n, a) in per.iter().enumerate() {
            assert!(approx_eq(*a, 5.0), "code {n} advanced {a}, expected 5.0");
        }

        let summed: f64 = per.iter().sum();
        let total = sh.advance.expect("advance is known");
        assert!(
            (summed - total).abs() < 1e-9,
            "per-code {summed} vs total {total}"
        );
    }

    /// The per-code advances are in user space, like the total — the CTM applies to both.
    ///
    /// Worth its own test because the two are computed on different lines: the total is summed in
    /// text space and scaled once, each entry is scaled as it is collected. A refactor that scaled
    /// only one of them would still pass the alignment test above.
    #[test]
    fn per_code_advances_carry_the_ctm_like_the_total_does() {
        let fonts = one_font();
        let mut i = Interpreter::new(&fonts);
        i.run(&ops("2 0 0 2 0 0 cm BT /F1 10 Tf 0 0 Td (AB) Tj ET"))
            .unwrap();

        let sh = &i.shown[0];
        let per = sh.code_advances.as_ref().expect("widths are known");
        for a in per {
            assert!(
                approx_eq(*a, 10.0),
                "a doubling CTM must double 5pt, got {a}"
            );
        }
        let summed: f64 = per.iter().sum();
        assert!(approx_eq(summed, sh.advance.unwrap()));
    }

    /// A code that decodes to several characters advances the pen once.
    ///
    /// `/Differences` names the `fi` glyph for code 100 (`d`), so `(dle)` is three codes and the
    /// four characters of `file`. An entry per character would misalign every advance after the
    /// ligature, and a total by character would be one glyph too wide.
    #[test]
    fn a_code_decoding_to_several_characters_advances_the_pen_once() {
        use crate::encoding::{BaseEncoding, SimpleEncoding};
        use crate::fonts::Decoder;

        let mut font = (*one_font()["F1"]).clone();
        font.decoder = Decoder::Simple(SimpleEncoding::new(
            BaseEncoding::WinAnsi,
            BTreeMap::from([(100u8, "fi".to_string())]),
        ));
        let fonts = BTreeMap::from([("F1".to_string(), std::sync::Arc::new(font))]);

        let mut i = Interpreter::new(&fonts);
        i.run(&ops("BT /F1 10 Tf 0 0 Td (dle) Tj ET")).unwrap();

        let sh = &i.shown[0];
        assert_eq!(sh.text, "file");
        assert_eq!(sh.codes, vec![100, 108, 101]);

        let per = sh.code_advances.as_ref().expect("this font carries widths");
        assert_eq!(per.len(), 3, "one entry per code, not per character");
        for (n, a) in per.iter().enumerate() {
            assert!(approx_eq(*a, 5.0), "code {n} advanced {a}, expected 5.0");
        }
        assert!(
            approx_eq(sh.advance.expect("advance is known"), 15.0),
            "three glyphs, not four"
        );
    }

    /// `Tw` reaches a single-byte code 32 only (PDF 32000-1 §9.3.3; docs/22-WORD-BOXES-SCOPE.md §9
    /// item 3).
    ///
    /// Every glyph in (i) to (iii) is 500/1000 em at 10 pt under `10 Tw`, so a code 32 that took
    /// word spacing advances 15 and one that did not advances 5; (iv) is Courier, 600/1000 em. All
    /// values are exact in binary floating point.
    #[test]
    fn word_spacing_is_added_to_a_single_byte_code_32_only() {
        // (i) A simple font: code 32 is one byte and takes `Tw`; its neighbours do not.
        let fonts = one_font();
        let mut i = Interpreter::new(&fonts);
        i.run(&ops("BT /F1 10 Tf 10 Tw 0 0 Td (A A) Tj ET"))
            .unwrap();
        let sh = &i.shown[0];
        assert_eq!(sh.codes, vec![65, 32, 65]);
        assert_eq!(sh.code_advances, Some(vec![5.0, 15.0, 5.0]));
        assert_eq!(sh.advance, Some(25.0));

        // (ii) A composite font with a two-byte codespace: the same code 32, in two bytes.
        let fonts = one_composite_font(
            b"1 begincodespacerange <0000> <ffff> endcodespacerange \
              2 beginbfchar <0001> <0041> <0020> <0042> endbfchar",
        );
        let mut i = Interpreter::new(&fonts);
        i.run(&ops("BT /F1 10 Tf 10 Tw 0 0 Td <000100200001> Tj ET"))
            .unwrap();
        let sh = &i.shown[0];
        assert_eq!(sh.codes, vec![1, 32, 1], "the same code 32, in two bytes");
        assert_eq!(sh.code_advances, Some(vec![5.0, 5.0, 5.0]));
        assert_eq!(sh.advance, Some(15.0));

        // (iii) A composite font whose `/ToUnicode` declares no codespace, so the interim split
        // reads one byte at a time. The byte 0x20 still takes no `Tw`.
        let fonts = one_composite_font(b"2 beginbfchar <41> <0041> <20> <0042> endbfchar");
        let mut i = Interpreter::new(&fonts);
        i.run(&ops("BT /F1 10 Tf 10 Tw 0 0 Td <412041> Tj ET"))
            .unwrap();
        let sh = &i.shown[0];
        assert_eq!(sh.codes, vec![65, 32, 65], "the split really was one byte");
        assert_eq!(
            sh.code_advances.as_ref().map(|a| a[1]),
            Some(5.0),
            "a composite font under Identity defines no single-byte code (PDF 32000-1 §9.7.5.2), \
             so its byte 0x20 takes no word spacing"
        );
        assert_eq!(sh.advance, Some(15.0));

        // (iv) A simple font as documents usually ship one: decoding through a `/ToUnicode`, with
        // standard-14 widths instead of `/Widths`. The gate reads the font's kind, not its decoder
        // or its width source, so code 32 still takes `Tw`.
        let mut courier = (*one_font()["F1"]).clone();
        courier.decoder = crate::fonts::Decoder::ToUnicode(std::sync::Arc::new(
            crate::cmap::ToUnicode::parse(b"2 beginbfchar <41> <0041> <20> <0020> endbfchar")
                .expect("test ToUnicode parses"),
        ));
        let metrics = crate::afm::for_base_font("Courier").expect("Courier is standard 14");
        courier.widths = crate::fonts::WidthSource::Standard14 {
            face: metrics.face,
            metrics,
        };
        let fonts = BTreeMap::from([("F1".to_string(), std::sync::Arc::new(courier))]);
        let mut i = Interpreter::new(&fonts);
        i.run(&ops("BT /F1 10 Tf 10 Tw 0 0 Td (A A) Tj ET"))
            .unwrap();
        let sh = &i.shown[0];
        assert_eq!(sh.codes, vec![65, 32, 65]);
        assert_eq!(sh.code_advances, Some(vec![6.0, 16.0, 6.0]));
        assert_eq!(sh.advance, Some(28.0));
    }

    // ---------------------------------------------------------------------------------------
    // The pen's travel as a vector (docs/22 §9 items 1 and 2)
    // ---------------------------------------------------------------------------------------

    fn approx_pair(got: (f64, f64), want: (f64, f64)) -> bool {
        approx_eq(got.0, want.0) && approx_eq(got.1, want.1)
    }

    /// A text matrix turned a quarter moves the pen up the page, and the travel says so.
    #[test]
    fn a_turned_text_matrix_moves_the_pen_along_y() {
        let fonts = one_font();
        let mut i = Interpreter::new(&fonts);
        i.run(&ops("BT /F1 10 Tf 0 1 -1 0 50 50 Tm (AB) Tj ET"))
            .unwrap();

        let sh = &i.shown[0];
        let d = sh.displacement.expect("widths are known");
        assert!(
            approx_pair(d, (0.0, 10.0)),
            "two 5pt glyphs up +y, got {d:?}"
        );
        assert!(
            approx_pair(sh.glyph_up, (-10.0, 0.0)),
            "the glyph tops point -x, got {:?}",
            sh.glyph_up
        );
        // The wire advance keeps its legacy value, measured along the text matrix's x alone.
        // Re-expressing it is left open — a known defect recorded in docs/22 — not this change.
        assert_eq!(sh.advance, Some(0.0));
    }

    /// A CTM turned a quarter carries the travel with it; `x_scale` kept only its length.
    #[test]
    fn a_turned_ctm_carries_the_displacement_with_it() {
        let fonts = one_font();
        let mut i = Interpreter::new(&fonts);
        i.run(&ops("0 1 -1 0 200 0 cm BT /F1 10 Tf 50 50 Td (AB) Tj ET"))
            .unwrap();

        let sh = &i.shown[0];
        let d = sh.displacement.expect("widths are known");
        assert!(
            approx_pair(d, (0.0, 10.0)),
            "the CTM turns +x to +y, got {d:?}"
        );
        assert!(
            approx_pair(sh.glyph_up, (-10.0, 0.0)),
            "got {:?}",
            sh.glyph_up
        );
        assert_eq!(sh.advance, Some(10.0), "the legacy advance is a length");
    }

    /// **On upright text the travel is the legacy advance, bit for bit.**
    ///
    /// Every box an upright run has ever had was quantized from `advance_total * ctm.x_scale()`,
    /// and the box is now built from `displacement.0`. With `Tm.b` and `CTM.b` zero and `CTM.a`
    /// positive, `ctm.a * total + ctm.c * ±0` is `total * sqrt(a * a)` exactly, because a binary64
    /// `sqrt(x²)` is `|x|`. An approximate comparison would pass a change that moved the last bit
    /// and, through quantization, a centipoint on some document.
    #[test]
    fn upright_displacement_is_bitwise_the_legacy_advance() {
        let fonts = one_font();
        let mut cases = 0;
        for ctm in [
            "1 0 0 1 0 0",
            "0.24 0 0 0.24 0 0",
            "1 0 0 -1 0 792",
            "1.3 0 0.4 0.9 0 0",
        ] {
            for tm in ["1 0 0 1 72 700", "9.96 0 0 9.96 30 40", "1 0 0.2 1 5 5"] {
                for tc in ["0", "0.37"] {
                    for tz in ["100", "83"] {
                        for tf in ["10", "1"] {
                            let src = format!(
                                "q {ctm} cm BT /F1 {tf} Tf {tc} Tc {tz} Tz {tm} Tm (AB CDEF) Tj ET Q"
                            );
                            let mut i = Interpreter::new(&fonts);
                            i.run(&ops(&src)).unwrap();
                            let sh = &i.shown[0];
                            let advance = sh.advance.expect("widths are known");
                            let (dx, dy) = sh.displacement.expect("present with the advance");
                            assert!(
                                dx.to_bits() == advance.to_bits() || (dx == 0.0 && advance == 0.0),
                                "{src}: displacement {dx:e} is not the legacy advance {advance:e}"
                            );
                            assert_eq!(dy, 0.0, "{src}");
                            cases += 1;
                        }
                    }
                }
            }
        }
        assert_eq!(cases, 96);
    }

    // ---------------------------------------------------------------------------------------
    // Decision #102 — a string set under character spacing of an em or more, a run per glyph
    // ---------------------------------------------------------------------------------------

    /// Every run's text, origin x and advance, so a row is compared whole.
    fn glyph_runs(i: &Interpreter<'_>) -> Vec<(String, f64, Option<f64>)> {
        i.shown
            .iter()
            .map(|s| (s.text.clone(), s.origin.0, s.advance))
            .collect()
    }

    fn glyph_row(row: &[(&str, f64)], advance: f64) -> Vec<(String, f64, Option<f64>)> {
        row.iter()
            .map(|&(t, x)| (t.to_string(), x, Some(advance)))
            .collect()
    }

    /// **A string set under character spacing of an em or more is a run per glyph, each its own
    /// width**, from where its glyph is drawn: 5 pt glyphs at 10 pt under 12 pt of `Tc` stand 17
    /// pt apart and are 5 pt wide each, and the pen still travels the spacing to the next string.
    #[test]
    fn a_string_set_an_em_or_more_apart_is_a_run_per_glyph_each_its_own_width() {
        let fonts = one_font();
        let mut i = Interpreter::new(&fonts);
        i.run(&ops("BT /F1 10 Tf 12 Tc 100 700 Td (ab c) Tj (d) Tj ET"))
            .unwrap();
        let row = [
            ("a", 100.0),
            ("b", 117.0),
            (" ", 134.0),
            ("c", 151.0),
            ("d", 168.0),
        ];
        assert_eq!(glyph_runs(&i), glyph_row(&row, 5.0));
        for s in &i.shown {
            assert_eq!(s.codes.len(), 1, "{:?}", s.text);
            assert_eq!(s.code_chars, vec![1], "{:?}", s.text);
            assert_eq!(s.code_advances, Some(vec![5.0]), "{:?}", s.text);
            assert_eq!(s.displacement, Some((5.0, 0.0)), "{:?}", s.text);
            assert_eq!(s.origin.1, 700.0, "{:?}", s.text);
        }
    }

    /// **Spacing under an em keeps a string one run**, as the tracking of ordinary type does, and
    /// an em exactly spreads it. The em is the size's magnitude, so a mirrored size compares the
    /// same; a size of 0 and a spacing that pulls glyphs together spread nothing.
    #[test]
    fn spacing_under_an_em_keeps_a_string_one_run() {
        let fonts = one_font();
        for (src, runs) in [
            ("BT /F1 10 Tf 9.99 Tc (ab) Tj ET", 1),
            ("BT /F1 10 Tf 10 Tc (ab) Tj ET", 2),
            ("BT /F1 -10 Tf 5 Tc (ab) Tj ET", 1),
            ("BT /F1 -10 Tf 10 Tc (ab) Tj ET", 2),
            ("BT /F1 0 Tf 1 Tc (ab) Tj ET", 1),
            ("BT /F1 10 Tf -12 Tc (ab) Tj ET", 1),
        ] {
            let mut i = Interpreter::new(&fonts);
            i.run(&ops(src)).unwrap();
            assert_eq!(i.shown.len(), runs, "{src}");
        }
    }

    /// **The corpus shape** (`KEY.2014` p103): a `TJ` number as wide as the spacing closes it
    /// between strings, so one value's glyphs abut across two strings while a string's own two
    /// glyphs stand a column apart — `(32)` ends one value and starts the next.
    #[test]
    fn a_tj_number_as_wide_as_the_spacing_closes_it_between_strings() {
        let fonts = one_font();
        let mut i = Interpreter::new(&fonts);
        i.run(&ops("BT /F1 10 Tf 12 Tc [(32) 1200 (48)] TJ ET"))
            .unwrap();
        let row = [("3", 0.0), ("2", 17.0), ("4", 22.0), ("8", 39.0)];
        assert_eq!(
            glyph_runs(&i),
            glyph_row(&row, 5.0),
            "`2` ends where `4` starts"
        );
    }

    /// **A glyph's travel is carried as a run's is**: through a text matrix that sets the size
    /// (`Tf 1` under `Tm`, as `KEY.2014` sets it) and a CTM that scales, and along a turned
    /// baseline, where it runs up the page and not along x.
    #[test]
    fn a_spread_glyph_travels_its_own_width_through_the_matrices() {
        let fonts = one_font();
        let mut i = Interpreter::new(&fonts);
        i.run(&ops(
            "q 2 0 0 2 0 0 cm BT /F1 1 Tf 3.5 Tc 10 0 0 10 50 60 Tm (ab) Tj ET Q",
        ))
        .unwrap();
        // Half a unit wide, four apart, under a text matrix of 10 and a CTM of 2.
        assert_eq!(
            glyph_runs(&i),
            glyph_row(&[("a", 100.0), ("b", 180.0)], 10.0)
        );
        assert_eq!(i.shown[1].displacement, Some((10.0, 0.0)));
        assert_eq!(i.shown[1].code_advances, Some(vec![10.0]));

        let mut i = Interpreter::new(&fonts);
        i.run(&ops("BT /F1 10 Tf 12 Tc 0 1 -1 0 100 100 Tm (ab) Tj ET"))
            .unwrap();
        let placed: Vec<_> = i.shown.iter().map(|s| (s.origin, s.displacement)).collect();
        assert_eq!(
            placed,
            [
                ((100.0, 100.0), Some((0.0, 5.0))),
                ((100.0, 117.0), Some((0.0, 5.0)))
            ]
        );
    }

    /// **A code decoding to several characters is one glyph and one run**, its characters whole: a
    /// ligature's `fi` is not cut in two.
    #[test]
    fn a_spread_glyph_keeps_every_character_its_code_decodes_to() {
        let fonts = one_composite_font(
            b"1 begincodespacerange <0000> <ffff> endcodespacerange \
              2 beginbfchar <0001> <00660069> <0002> <0078> endbfchar",
        );
        let mut i = Interpreter::new(&fonts);
        i.run(&ops("BT /F1 10 Tf 12 Tc <00010002> Tj ET")).unwrap();
        let runs: Vec<_> = i
            .shown
            .iter()
            .map(|s| (s.text.as_str(), s.codes.clone(), s.code_chars.clone()))
            .collect();
        assert_eq!(runs, [("fi", vec![1], vec![2]), ("x", vec![2], vec![1])]);
    }

    /// **A string holding a code of no known width stays one run**, with no advance and so no box,
    /// as any such string has: no width sets a glyph's run.
    #[test]
    fn a_spread_string_with_a_code_of_no_known_width_stays_one_run() {
        let fonts = one_font();
        let mut i = Interpreter::new(&fonts);
        i.run(&ops("BT /F1 10 Tf 12 Tc (a\\351) Tj ET")).unwrap();
        assert_eq!(glyph_runs(&i), [("aé".to_string(), 0.0, None)]);
    }

    /// **A `TJ` gap after a spread string writes its space on the string's last glyph**, where the
    /// gap opens, as it writes it on the last run of any string.
    #[test]
    fn a_tj_gap_after_a_spread_string_writes_its_space_on_its_last_glyph() {
        let fonts = one_font();
        let mut i = Interpreter::new(&fonts);
        i.run(&ops("BT /F1 10 Tf 12 Tc [(ab) -400 (c)] TJ ET"))
            .unwrap();
        assert_eq!(
            texts_and_flags(&i),
            [run_of("a", &[]), run_of("b ", &[1]), run_of("c", &[])]
        );
    }

    /// Fail-closed means *nothing* survives, including text shown before the bad token.
    ///
    /// Moved here at M7 from `tests/extraction.rs`, which reached into this module to assert it
    /// and so made `content` and `ops` public for one test. Strengthened in the move: the
    /// original ran against an interpreter that had shown nothing yet, so it would have held even
    /// if partial output were kept. This one shows real text first, then hits the bad token.
    #[test]
    fn text_shown_before_an_unknown_operator_is_discarded_too() {
        let fonts = one_font();

        // Control: without the bad token the same stream does show text, so the assertion below
        // is about the refusal and not about a stream that never produced anything.
        let mut ok = Interpreter::new(&fonts);
        ok.run(&ops("BT /F1 12 Tf 10 10 Td (hello) Tj ET"))
            .expect("the control stream is valid");
        assert_eq!(ok.shown.len(), 1, "the control must show text");

        let mut i = Interpreter::new(&fonts);
        let e = i
            .run(&ops("BT /F1 12 Tf 10 10 Td (hello) Tj UnknownOp ET"))
            .unwrap_err();
        assert_eq!(e.code(), "unsupported");
        assert!(
            i.shown.is_empty(),
            "a run that refused must not leave {} shown item(s) behind",
            i.shown.len()
        );
    }

    #[test]
    fn a_known_no_op_operator_does_not_stop_the_parse() {
        let fonts = no_fonts();
        let mut i = Interpreter::new(&fonts);
        // Colour, path and clipping operators are acknowledged, not refused.
        i.run(&ops("q 0 0 1 RG 1 1 1 rg 10 10 m 20 20 l S W n Q"))
            .expect("standard operators are handled");
    }

    #[test]
    fn graphics_state_stacks() {
        let fonts = no_fonts();
        let mut i = Interpreter::new(&fonts);
        i.run(&ops("q 2 0 0 2 0 0 cm Q")).unwrap();
        assert_eq!(
            i.gs.ctm,
            Matrix::IDENTITY,
            "Q must restore the matrix q saved"
        );
    }

    #[test]
    fn q_and_q_restore_the_text_state() {
        // A font and size set inside `q … Q` for one string do not carry past the `Q`.
        let mut fonts = one_font();
        let f2 = std::sync::Arc::new(Font {
            id: "F2".into(),
            ..(*fonts["F1"]).clone()
        });
        fonts.insert("F2".into(), f2);
        let mut i = Interpreter::new(&fonts);
        i.run(&ops(
            "BT /F1 10 Tf 2 Tc ET q BT /F2 12 Tf 0 Tc (a) Tj ET Q BT 0 0 Td (b) Tj ET",
        ))
        .unwrap();
        let shown: Vec<(&str, f64)> = i
            .shown
            .iter()
            .map(|s| (s.font_id.as_str(), s.font_size))
            .collect();
        assert_eq!(shown, vec![("F2", 12.0), ("F1", 10.0)]);
        assert!(
            (i.ts.char_spacing - 2.0).abs() < 1e-9,
            "Q restores Tc as well"
        );
    }

    #[test]
    fn a_code_the_declared_map_leaves_unmapped_is_read_through_what_the_font_states() {
        use crate::encoding::{BaseEncoding, SimpleEncoding};
        let mut fonts = one_font();
        let mut differences = BTreeMap::new();
        differences.insert(0x21u8, "uni0915".to_string());
        let mut fallback = BTreeMap::new();
        fallback.insert(0x21u32, "क".to_string());
        let f1 = Font {
            decoder: crate::fonts::Decoder::Simple(SimpleEncoding::new(
                BaseEncoding::WinAnsi,
                differences,
            )),
            fallback: std::sync::Arc::new(fallback),
            ..(*fonts["F1"]).clone()
        };
        fonts.insert("F1".into(), std::sync::Arc::new(f1));
        let mut i = Interpreter::new(&fonts);
        // `!` is code 0x21, which /Differences names `uni0915`; 0x81 WinAnsi leaves undefined and
        // the font states nothing for.
        i.run(&ops("BT /F1 10 Tf (!A) Tj (\\201) Tj (B) Tj ET"))
            .unwrap();
        let texts: Vec<&str> = i.shown.iter().map(|s| s.text.as_str()).collect();
        assert_eq!(texts, vec!["कA", "B"]);
        assert_eq!((i.fallback_runs, i.dropped_runs), (1, 1));
    }

    #[test]
    fn an_unbalanced_restore_does_not_panic() {
        let fonts = no_fonts();
        let mut i = Interpreter::new(&fonts);
        i.run(&ops("Q Q Q")).expect("a stray Q is survivable");
        assert_eq!(i.gs.ctm, Matrix::IDENTITY);
    }

    #[test]
    fn showing_text_without_a_font_is_malformed_not_silent() {
        let fonts = no_fonts();
        let mut i = Interpreter::new(&fonts);
        let e = i.run(&ops("BT (hello) Tj ET")).unwrap_err();
        assert_eq!(e.code(), "malformed");
    }

    #[test]
    fn a_missing_font_resource_is_named() {
        let fonts = no_fonts();
        let mut i = Interpreter::new(&fonts);
        let e = i.run(&ops("BT /F9 12 Tf (hi) Tj ET")).unwrap_err();
        assert_eq!(e.code(), "missing_part");
        assert!(e.to_string().contains("F9"));
    }

    #[test]
    fn mcid_is_captured_from_bdc_and_never_invented() {
        let fonts = no_fonts();
        let mut i = Interpreter::new(&fonts);
        i.run(&ops("/P <</MCID 7>> BDC EMC")).unwrap();
        assert_eq!(i.current_mcid(), None, "EMC pops the scope");

        let mut j = Interpreter::new(&fonts);
        j.run(&ops("/P <</MCID 7>> BDC")).unwrap();
        assert_eq!(j.current_mcid(), Some(7));

        let mut k = Interpreter::new(&fonts);
        k.run(&ops("/P BMC")).unwrap();
        assert_eq!(
            k.current_mcid(),
            None,
            "BMC has no MCID, and none is invented"
        );
    }

    #[test]
    fn an_artifact_sequence_is_flagged_through_any_nesting() {
        // v1-S3. `/Artifact` marks page furniture — running heads, folios, rules. The whole
        // stack is asked, not the innermost frame: a `/Span` nested inside an artifact is still
        // artifact content, and reading only the innermost would call it body text.
        let fonts = no_fonts();

        let mut i = Interpreter::new(&fonts);
        i.run(&ops("/Artifact BMC")).unwrap();
        assert!(i.inside_artifact());

        let mut j = Interpreter::new(&fonts);
        j.run(&ops("/Artifact BMC /Span <</MCID 3>> BDC")).unwrap();
        assert!(j.inside_artifact(), "nesting does not un-mark an artifact");
        assert_eq!(j.current_mcid(), Some(3), "the inner id is still captured");

        let mut k = Interpreter::new(&fonts);
        k.run(&ops("/Artifact BMC EMC")).unwrap();
        assert!(!k.inside_artifact(), "EMC pops the artifact scope");

        // And ordinary content is not an artifact just because something was marked.
        let mut m = Interpreter::new(&fonts);
        m.run(&ops("/P <</MCID 0>> BDC")).unwrap();
        assert!(!m.inside_artifact());

        // What an inner sequence carries of the artifact around it ends with that artifact.
        let mut n = Interpreter::new(&fonts);
        n.run(&ops("/Span BMC /Artifact BMC /P BMC EMC")).unwrap();
        assert!(n.inside_artifact());
        n.run(&ops("EMC")).unwrap();
        assert!(
            !n.inside_artifact(),
            "the `/Span` outside it is no artifact"
        );
    }

    #[test]
    fn a_property_list_given_by_name_is_counted_rather_than_read_as_absent() {
        // v1-S3. `BDC` may name a `/Properties` entry instead of writing the dictionary inline
        // (§14.6.2). This profile does not resolve that, so the id is unknown — and an UNREAD id
        // is not an ABSENT one. Counted so the artifact can declare the difference.
        let fonts = no_fonts();

        let mut i = Interpreter::new(&fonts);
        i.run(&ops("/P /MC0 BDC")).unwrap();
        assert_eq!(i.current_mcid(), None, "nothing is invented for it");
        assert_eq!(i.props_by_name, 1, "but the gap is counted");

        let mut j = Interpreter::new(&fonts);
        j.run(&ops("/P <</MCID 4>> BDC")).unwrap();
        assert_eq!(j.props_by_name, 0, "an inline property list is not a gap");
    }

    #[test]
    fn malformed_operands_are_refused() {
        let fonts = no_fonts();
        // `cm` with four operands instead of six.
        let mut i = Interpreter::new(&fonts);
        assert!(i.run(&ops("1 0 0 1 cm")).is_err());
        // `Tf` with a number where the font name goes.
        let mut j = Interpreter::new(&fonts);
        assert!(j.run(&ops("BT 5 12 Tf ET")).is_err());
    }

    #[test]
    fn a_positive_tj_adjustment_never_synthesizes_a_space() {
        // A positive adjustment closes a gap; only a sufficiently negative one opens a word
        // break. Asserted behaviourally, because a comparison between two constants is decided
        // by the compiler and would be optimized away.
        let fonts = no_fonts();
        let mut i = Interpreter::new(&fonts);
        // No font, so the strings would error — but the numeric arm runs first and must not
        // push a synthesized space onto an empty run list.
        let _ = i.show_adjusted(&[lopdf::Object::Integer(500)]);
        assert!(i.shown.is_empty(), "a positive adjustment produced output");

        let _ = i.show_adjusted(&[lopdf::Object::Integer(-2000)]);
        assert!(
            i.shown.is_empty(),
            "a negative adjustment with no preceding run must not invent one"
        );
    }

    // ---------------------------------------------------------------------------------------
    // A TJ gap follows the pen (docs/22-WORD-BOXES-SCOPE.md §9 item 4)
    // ---------------------------------------------------------------------------------------

    /// Every run's text and flagged indices, so a row is compared whole.
    fn texts_and_flags(i: &Interpreter<'_>) -> Vec<(String, Vec<u32>)> {
        i.shown
            .iter()
            .map(|s| (s.text.clone(), s.synthesized_indices.clone()))
            .collect()
    }

    fn run_of(text: &str, flags: &[u32]) -> (String, Vec<u32>) {
        (text.to_string(), flags.to_vec())
    }

    /// After the pen is placed again, a `TJ` number measures from the new origin (PDF 32000-1
    /// §9.4.3), so it is no evidence of a gap after the run drawn before. The corpus shape is the
    /// `Tm` row: a producer re-placing the pen on the same line wrote 'i ncluded' and 'Y OUR'.
    #[test]
    fn a_tj_gap_after_the_pen_was_placed_again_writes_no_space() {
        let fonts = one_font();
        for (op, src) in [
            ("BT", "BT /F1 10 Tf (ab) Tj ET BT [-400 (cd)] TJ ET"),
            ("Td", "BT /F1 10 Tf (ab) Tj 0 -12 Td [-400 (cd)] TJ ET"),
            ("TD", "BT /F1 10 Tf (ab) Tj 0 -12 TD [-400 (cd)] TJ ET"),
            ("T*", "BT /F1 10 Tf 12 TL (ab) Tj T* [-400 (cd)] TJ ET"),
            (
                "Tm",
                "BT /F1 10 Tf (ab) Tj 1 0 0 1 0 0 Tm [-400 (cd)] TJ ET",
            ),
            ("'", "BT /F1 10 Tf 12 TL (ab) Tj () ' [-400 (cd)] TJ ET"),
            (
                "\"",
                "BT /F1 10 Tf 12 TL (ab) Tj 0 0 () \" [-400 (cd)] TJ ET",
            ),
            (
                "a cm that moves",
                "BT /F1 10 Tf (ab) Tj 1 0 0 1 0 -12 cm [-400 (cd)] TJ ET",
            ),
            (
                "a Q restoring a CTM a cm changed",
                "BT /F1 10 Tf q 1 0 0 1 0 12 cm (ab) Tj Q [-400 (cd)] TJ ET",
            ),
            (
                "BT on another line (probe p25)",
                "BT /F1 10 Tf 50 50 Td (ab) Tj ET BT /F1 10 Tf 50 100 Td [-400 (cd)] TJ ET",
            ),
        ] {
            let mut i = Interpreter::new(&fonts);
            i.run(&ops(src)).unwrap_or_else(|e| panic!("{op}: {e}"));
            assert_eq!(
                texts_and_flags(&i),
                [run_of("ab", &[]), run_of("cd", &[])],
                "{op} placed the pen, so the number opened no gap after 'ab': {src}"
            );
            if op == "Tm" {
                // The number still moves the pen: only the space is withheld.
                assert!(
                    approx_eq(i.shown[1].origin.0, 4.0),
                    "-400 at 10 pt moves 'cd' 4 pt from the new origin, got {}",
                    i.shown[1].origin.0
                );
            }
        }
    }

    /// A number with nothing between it and the last run but operators that leave the pen where
    /// it stands still opens a gap after that run. The colour row is the corpus shape: 147
    /// synthesized spaces cross only `rg`/`RG`/`g`/`G`/`k`/`K`, all genuine word gaps.
    ///
    /// `BI`/`ID`/`EI` is not covered: lopdf collapses the inline image into one operation, and a
    /// unit-test stream for it is fragile.
    #[test]
    fn a_tj_gap_the_pen_opened_from_the_last_run_still_writes_its_space() {
        let fonts = one_font();
        let between = |x: &str| format!("BT /F1 10 Tf (ab) Tj {x} [-400 (cd)] TJ ET");
        let rows = [
            (
                "same array",
                "BT /F1 10 Tf [(ab) -400 (cd)] TJ ET".to_string(),
            ),
            (
                "across TJ",
                "BT /F1 10 Tf [(ab)] TJ [-400 (cd)] TJ ET".to_string(),
            ),
            ("Tj then TJ", between("")),
            (
                "trailing number",
                "BT /F1 10 Tf [(ab) -400] TJ (cd) Tj ET".to_string(),
            ),
            ("colour", between("0 0 0.5 rg 0 0 0.5 RG")),
            ("gray and cmyk", between("0 g 0 G 0 0 0 1 k 0 0 0 1 K")),
            ("Tf", between("/F1 12 Tf")),
            ("Tc", between("1 Tc")),
            ("Tw", between("2 Tw")),
            ("Tz", between("90 Tz")),
            ("TL", between("14 TL")),
            ("Ts", between("3 Ts")),
            ("Tr", between("3 Tr")),
            (
                "marked content",
                between("/Span <</MCID 1>> BDC EMC /P BMC EMC /X MP"),
            ),
            ("q alone", between("q")),
            (
                "q, colour, Q with the CTM unchanged",
                between("q 1 0 0 rg Q"),
            ),
            ("an identity cm", between("1 0 0 1 0 0 cm")),
            ("general graphics state", between("1 w [] 0 d /GS0 gs")),
            (
                "path, paint, clip, shading, XObject, Type 3, compatibility",
                between(
                    "0 0 m 10 0 l 0 0 1 1 2 2 c h S 0 0 5 5 re W n /Sh0 sh /Im0 Do 0 0 d0 BX EX",
                ),
            ),
            (
                "an empty string",
                "BT /F1 10 Tf (ab) Tj [() -400 (cd)] TJ ET".to_string(),
            ),
        ];
        for (what, src) in rows {
            let mut i = Interpreter::new(&fonts);
            i.run(&ops(&src)).unwrap_or_else(|e| panic!("{what}: {e}"));
            assert_eq!(
                texts_and_flags(&i),
                [run_of("ab ", &[2]), run_of("cd", &[])],
                "{what} left the pen where 'ab' ended, so the gap is after 'ab': {src}"
            );
        }
    }

    /// **Each gap's space takes the run's count of characters, gap after gap**: in one array, in
    /// the next `TJ`, and on a run a later string began, counted in characters and not in bytes.
    #[test]
    fn a_runs_gap_spaces_are_numbered_in_characters_gap_after_gap() {
        let fonts = one_font();
        let mut i = Interpreter::new(&fonts);
        i.run(&ops(
            "BT /F1 10 Tf [(caf\\351) -400 -400] TJ [-400] TJ [-400 (d) -400 -400] TJ ET",
        ))
        .unwrap();
        assert_eq!(
            texts_and_flags(&i),
            [
                run_of("caf\u{e9}    ", &[4, 5, 6, 7]),
                run_of("d  ", &[1, 2])
            ]
        );
    }

    /// Once the pen is placed, the next string it draws is what a following number measures from.
    /// A string later dropped as undecodable counts too: its text was on the page, and suppressing
    /// the gap after it would fuse the last kept run with the next one across text the reader
    /// lost (the 01030000000159 shape).
    #[test]
    fn a_placed_pen_is_anchored_by_the_next_string_it_draws() {
        let fonts = one_font();

        let mut i = Interpreter::new(&fonts);
        i.run(&ops(
            "BT /F1 10 Tf (ab) Tj 1 0 0 1 0 0 Tm [-400 (cd) -400 (ef)] TJ ET",
        ))
        .unwrap();
        assert_eq!(
            texts_and_flags(&i),
            [run_of("ab", &[]), run_of("cd ", &[2]), run_of("ef", &[])]
        );

        let mut i = Interpreter::new(&fonts);
        i.run(&ops("BT /F1 10 Tf 12 TL (ab) Tj (cd) ' [-400 (ef)] TJ ET"))
            .unwrap();
        assert_eq!(
            texts_and_flags(&i),
            [run_of("ab", &[]), run_of("cd ", &[2]), run_of("ef", &[])],
            "' draws 'cd' after its line move, so the gap is after 'cd'"
        );

        let mut i = Interpreter::new(&fonts);
        i.run(&ops(
            "BT /F1 10 Tf 12 TL (ab) Tj 0 0 (cd) \" [-400 (ef)] TJ ET",
        ))
        .unwrap();
        assert_eq!(
            texts_and_flags(&i),
            [run_of("ab", &[]), run_of("cd ", &[2]), run_of("ef", &[])],
            "\" draws 'cd' after its line move, so the gap is after 'cd'"
        );

        let mut i = Interpreter::new(&fonts);
        i.run(&ops(
            "BT /F1 10 Tf (ab) Tj 1 0 0 1 0 0 Tm [<81> -400 (cd)] TJ ET",
        ))
        .unwrap();
        // WinAnsi leaves 0x81 unmapped, so this proves the drop path was reached.
        assert_eq!(i.dropped_runs, 1, "the <81> run must be dropped");
        assert_eq!(
            texts_and_flags(&i),
            [run_of("ab ", &[2]), run_of("cd", &[])],
            "a dropped string still drew text, so the gap after it lands on the last run kept"
        );
    }

    /// A length past `f64`'s range is finite, as `hypot`'s is, so a hostile coordinate is
    /// refused as it was; within range it is the correctly rounded root.
    #[test]
    fn a_length_past_the_range_stays_finite() {
        assert_eq!(length(3.0, -4.0), 5.0);
        for (a, b) in [(1e200, 1e200), (-1e200, 3.0), (2.0, f64::MAX)] {
            let l = length(a, b);
            assert!(l.is_finite() && l >= a.abs().max(b.abs()), "{a} {b}: {l}");
        }
        // The length itself, not the larger side: a slice that wide is still a slice.
        let l = length(1e155, 1e155);
        assert!((l / 1.414_213_562_373_095e155 - 1.0).abs() < 1e-15, "{l}");
        assert_eq!(length(f64::INFINITY, f64::NAN), f64::INFINITY);
        assert!(length(f64::NAN, 1.0).is_nan());
    }
}
