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

//! Matrices and text state (PDF 32000-1 §9.4.4).
//!
//! Float math lives here and inside `quantize`, and nowhere else. Everything that leaves this
//! module for the wire has been through [`ethos_parser_core::quantize`] into integer centipoints.

/// A 2-D affine transform, `[a b c d e f]`, as PDF writes it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Matrix {
    /// Row 1, column 1.
    pub a: f64,
    /// Row 1, column 2.
    pub b: f64,
    /// Row 2, column 1.
    pub c: f64,
    /// Row 2, column 2.
    pub d: f64,
    /// Translation in x.
    pub e: f64,
    /// Translation in y.
    pub f: f64,
}

impl Matrix {
    /// The identity transform.
    pub const IDENTITY: Self = Self {
        a: 1.0,
        b: 0.0,
        c: 0.0,
        d: 1.0,
        e: 0.0,
        f: 0.0,
    };

    /// Construct from the six operands of `cm` or `Tm`.
    pub fn new(a: f64, b: f64, c: f64, d: f64, e: f64, f: f64) -> Self {
        Self { a, b, c, d, e, f }
    }

    /// Pure translation.
    pub fn translate(tx: f64, ty: f64) -> Self {
        Self {
            e: tx,
            f: ty,
            ..Self::IDENTITY
        }
    }

    /// `self × other`, in PDF's row-vector convention: apply `self` first, then `other`.
    pub fn then(self, other: Self) -> Self {
        Self {
            a: self.a * other.a + self.b * other.c,
            b: self.a * other.b + self.b * other.d,
            c: self.c * other.a + self.d * other.c,
            d: self.c * other.b + self.d * other.d,
            e: self.e * other.a + self.f * other.c + other.e,
            f: self.e * other.b + self.f * other.d + other.f,
        }
    }

    /// Transform a point.
    ///
    /// `cfg(test)` at M7, when nothing outside the composition tests transformed a bare point.
    /// v1-S1 gave it a real caller: path geometry arrives in user space and has to be carried
    /// through the CTM the same way a glyph origin is.
    pub fn apply(self, x: f64, y: f64) -> (f64, f64) {
        (
            self.a * x + self.c * y + self.e,
            self.b * x + self.d * y + self.f,
        )
    }

    /// Transform a vector, not a point: no translation.
    ///
    /// A text run's travel is a direction and a length, and §8.3.2 carries it through only the
    /// linear part of a matrix. [`Self::apply`] would add the matrix's origin to it.
    pub fn apply_linear(self, x: f64, y: f64) -> (f64, f64) {
        (self.a * x + self.c * y, self.b * x + self.d * y)
    }

    /// The horizontal scale this matrix applies, for turning a text-space advance into user
    /// space.
    pub fn x_scale(self) -> f64 {
        (self.a * self.a + self.b * self.b).sqrt()
    }

    /// The vertical scale this matrix applies.
    ///
    /// The counterpart to [`Self::x_scale`], and it exists for the same reason: a length measured
    /// in the matrix's source space is not a length in its target space. Ascent and descent are
    /// glyph-space lengths, so an ink box built from them needs this exactly as an advance needs
    /// `x_scale`.
    ///
    /// **Why the two were not symmetric before.** `x_scale` arrived with the advance, which is
    /// horizontal, and nothing asked for the vertical half until the ink box was checked against
    /// the page it was drawn on. The box was scaling ascent and descent by the raw `Tf` operand —
    /// so on a document that sets `Tf /F 1` and carries the type size in the text matrix, every
    /// box came out about a point tall while its *width* was already fully transformed. The two
    /// axes of one rectangle were in different spaces.
    pub fn y_scale(self) -> f64 {
        (self.c * self.c + self.d * self.d).sqrt()
    }
}

/// Graphics state that matters to text placement, and what a chart's bars are read from.
///
/// The fill colour is here since decision #42: a chart's series is the bars painted in one colour,
/// and its legend names that colour. The line width, cap and dash, and the rectangle the page clips
/// to, are here since decision #105: a straight line stroked a point wide or more is a chart's
/// bar, and what the page clips away feeds no chart.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GraphicsState {
    /// The current transformation matrix.
    pub ctm: Matrix,
    /// The colour the next fill paints in.
    pub fill: Fill,
    /// Whether [`Self::fill`] was set in a device colour space — by `g`, `rg` or `k`, or `sc` or
    /// `scn` after `cs` named `/DeviceGray`, `/DeviceRGB` or `/DeviceCMYK` — where its operands
    /// mean one colour whatever the document (decision #139). `true` to begin with: DeviceGray.
    pub fill_device: bool,
    /// How many components the space [`Self::fill`] was set in has, where its components read as a
    /// device colour's — a device space, or one the page's `/ColorSpace` resolves so — and 0 where
    /// they do not (decision #156). 1 to begin with: DeviceGray.
    pub fill_space: u8,
    /// Whether `cs` named the fill's space and no colour was set in it since, so the fill is that
    /// space's initial colour, black (32000-1 §8.6.8; decision #156, second review).
    pub fill_initial: bool,
    /// Whether a `gs` set a graphics-state parameter dictionary this reader does not resolve —
    /// whose `/ca` may make a fill transparent, or its `/BM` blend it — since the state was last
    /// saved (decision #139). A fill painted under one has no colour this reader compares.
    pub ext_gstate: bool,
    /// Whether a clip path of a shape other than one rectangle was set since the state was last
    /// saved (decision #139): [`Self::clip`] then holds less than it should, so a fill painted
    /// under it has no colour this reader compares.
    pub clip_unknown: bool,
    /// Whether a `gs` set a graphics state that may change a fill's colour as painted — a blend
    /// mode, a soft mask, a fill alpha under one — or that this reader did not resolve, since the
    /// state was last saved (decision #139). Text drawn under one is not compared with what lies
    /// beneath it.
    pub text_blends: bool,
    /// The box a form's `/BBox` clips what it draws to, carried through its `/Matrix` and the CTM
    /// — every enclosing form's, intersected — or `None` outside every form (decision #139). Read
    /// only where what was painted is recorded.
    pub form_clip: Option<crate::content::PathRect>,
    /// The colour the next stroke paints in (`point-labels-v1`), set and compared as
    /// [`Self::fill`] is: a line chart's series are told apart by it.
    pub stroke: Fill,
    /// Whether [`Self::stroke`] was set in a device colour space, as [`Self::fill_device`] says
    /// of the fill (decision #154): only there is a white stroke known to be white.
    pub stroke_device: bool,
    /// The width the next stroke paints, in user space (`w`; 1 to begin with, 32000-1 Table 52).
    pub line_width: f64,
    /// The cap the next stroke ends in (`J`): 0 butt, 1 round, 2 projecting square.
    pub line_cap: i64,
    /// Whether a dash pattern is set (`d` with dashes): a dashed line is no bar.
    pub dashed: bool,
    /// The rectangle the page clips to, where each clip path set is one rectangle; `None` where
    /// none is. A clip path of any other shape leaves it as it was: text and paths are clipped
    /// away only where the clip is known.
    pub clip: Option<crate::content::PathRect>,
    /// The box around the glyphs of each text object whose runs set a clip still in force,
    /// intersected, or `None` where none is (decision #139). Read only where paint shows a mode-7
    /// clip: a clip that has shown paint still clips what is painted after it (review).
    pub text_clip: Option<crate::content::PathRect>,
    /// The box around the glyphs the open text object has set as a clip, in modes 4 to 7 and any
    /// font but a Type 3 one, or `None` where it has set none (decision #139, fifth review): `ET`
    /// intersects it into [`Self::text_clip`]. Saved with the state, so a `Q` inside the text
    /// object takes back the glyphs set since its `q`, as Ghostscript does.
    pub text_clip_glyphs: Option<crate::content::PathRect>,
}

impl Default for GraphicsState {
    fn default() -> Self {
        Self {
            ctm: Matrix::IDENTITY,
            fill: Fill::BLACK,
            fill_device: true,
            fill_space: 1,
            fill_initial: false,
            ext_gstate: false,
            clip_unknown: false,
            text_blends: false,
            form_clip: None,
            stroke: Fill::BLACK,
            stroke_device: true,
            line_width: 1.0,
            line_cap: 0,
            dashed: false,
            clip: None,
            text_clip: None,
            text_clip_glyphs: None,
        }
    }
}

/// A fill colour as the content stream set it (decision #42): its components in thousandths, and
/// how many there are — one for a gray, three for an RGB, four for a CMYK, the space's own count
/// for a colour space named with `cs`.
///
/// Compared, never converted: two bars are one series when the page painted them with the same
/// operands. `count` 0 is a colour this reader does not know — a pattern, or a space just named
/// and not yet given a colour — and matches nothing, not even itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Fill {
    /// The components, in thousandths, unused ones zero.
    pub components: [i32; 4],
    /// How many components the colour has; 0 when it is unknown.
    pub count: u8,
}

impl Fill {
    /// The fill the graphics state starts with: DeviceGray black (32000-1 Table 52).
    pub const BLACK: Fill = Fill {
        components: [0; 4],
        count: 1,
    };

    /// A colour this reader does not know.
    pub const UNKNOWN: Fill = Fill {
        components: [0; 4],
        count: 0,
    };

    /// The colour `g`, `rg`, `k`, `sc` or `scn` sets: one to four numbers, or
    /// [`Fill::UNKNOWN`] for anything else — a pattern's name, or operands that are not numbers.
    pub fn of(operands: &[lopdf::Object]) -> Fill {
        let mut components = [0; 4];
        if operands.is_empty() || operands.len() > 4 {
            return Fill::UNKNOWN;
        }
        for (slot, operand) in components.iter_mut().zip(operands) {
            let value = match operand {
                lopdf::Object::Integer(i) => *i as f64,
                lopdf::Object::Real(r) => f64::from(*r),
                _ => return Fill::UNKNOWN,
            };
            if !value.is_finite() {
                return Fill::UNKNOWN;
            }
            *slot = (value * 1000.0).round().clamp(-1e9, 1e9) as i32;
        }
        Fill {
            components,
            count: operands.len() as u8,
        }
    }

    /// Whether this is white paper's colour: gray or RGB at full value, or CMYK with no ink.
    pub fn is_white(self) -> bool {
        let used = &self.components[..usize::from(self.count)];
        match self.count {
            1 | 3 => used.iter().all(|&c| c >= 970),
            4 => used.iter().all(|&c| c <= 30),
            _ => false,
        }
    }

    /// Whether this is white exactly (decision #139): gray or RGB components of one, or CMYK of
    /// nought, as the operands are stored, to a thousandth. No near colour is white here.
    pub fn is_exactly_white(self) -> bool {
        let used = &self.components[..usize::from(self.count)];
        match self.count {
            1 | 3 => used.iter().all(|&c| c == 1000),
            4 => used.iter().all(|&c| c == 0),
            _ => false,
        }
    }

    /// Whether two bars painted in these colours are one series: the same known colour.
    pub fn same(self, other: Fill) -> bool {
        self.count != 0 && self == other
    }

    /// Whether a legend's swatch painted in this colour keys bars painted in `other` (decision
    /// #105): a known colour with as many components, each within [`NEAR_COLOUR`] thousandths of
    /// the bars' — one colour to the eye, where a producer painted the swatch apart from the bars.
    pub fn near(self, other: Fill) -> bool {
        self.count != 0
            && self.count == other.count
            && self
                .components
                .iter()
                .zip(other.components)
                .all(|(a, b)| (a - b).abs() <= NEAR_COLOUR)
    }
}

/// How many thousandths a legend swatch's colour may stand from its bars' in each component
/// (decision #105).
pub const NEAR_COLOUR: i32 = 5;

/// Text state, per PDF 32000-1 Table 105, restricted to what affects position.
#[derive(Debug, Clone, PartialEq)]
pub struct TextState {
    /// Current font resource name, set by `Tf`. Shared, so a `q` that saves the state copies no
    /// name, however long (decision #211).
    pub font_id: Option<std::sync::Arc<str>>,
    /// Font size in text-space units, set by `Tf`.
    pub font_size: f64,
    /// `Tc` — character spacing, unscaled text units.
    pub char_spacing: f64,
    /// `Tw` — word spacing, applied to single-byte code 32 only.
    pub word_spacing: f64,
    /// `Tz` — horizontal scaling, stored as a **fraction** (100% → 1.0).
    ///
    /// pdf-inspector implements no `Tz` at all, so its advance widths are wrong on any document
    /// that uses it (parity checklist P6-adjacent).
    pub horizontal_scale: f64,
    /// `TL` — leading.
    pub leading: f64,
    /// `Ts` — rise.
    pub rise: f64,
    /// `Tr` — rendering mode. Mode 3 is invisible text.
    pub render_mode: i64,
    /// The text matrix.
    pub text_matrix: Matrix,
    /// The text line matrix — where the current line began.
    pub line_matrix: Matrix,
}

impl Default for TextState {
    fn default() -> Self {
        Self {
            font_id: None,
            font_size: 0.0,
            char_spacing: 0.0,
            word_spacing: 0.0,
            horizontal_scale: 1.0,
            leading: 0.0,
            rise: 0.0,
            render_mode: 0,
            text_matrix: Matrix::IDENTITY,
            line_matrix: Matrix::IDENTITY,
        }
    }
}

impl TextState {
    /// `BT` — reset both text matrices to the identity.
    pub fn begin_text(&mut self) {
        self.text_matrix = Matrix::IDENTITY;
        self.line_matrix = Matrix::IDENTITY;
    }

    /// `Td` — move to the start of the next line, offset from the current line start.
    pub fn next_line_offset(&mut self, tx: f64, ty: f64) {
        self.line_matrix = Matrix::translate(tx, ty).then(self.line_matrix);
        self.text_matrix = self.line_matrix;
    }

    /// `T*` — move down by the leading.
    pub fn next_line(&mut self) {
        let leading = self.leading;
        self.next_line_offset(0.0, -leading);
    }

    /// `Tm` — set both matrices.
    pub fn set_matrix(&mut self, m: Matrix) {
        self.text_matrix = m;
        self.line_matrix = m;
    }

    /// The rendering matrix for a glyph, per §9.4.4.
    pub fn rendering_matrix(&self, ctm: Matrix) -> Matrix {
        let scale = Matrix::new(
            self.font_size * self.horizontal_scale,
            0.0,
            0.0,
            self.font_size,
            0.0,
            self.rise,
        );
        scale.then(self.text_matrix).then(ctm)
    }

    /// Advance the text matrix after showing a glyph.
    ///
    /// `tx = ((w0 − Tj/1000) × Tfs + Tc + Tw) × Th`, where `Tw` applies only to a single-byte
    /// code 32. **`Th` multiplies the whole expression**, including the spacing terms — omitting
    /// it, as pdf-inspector does by not implementing `Tz` at all, misplaces every subsequent
    /// glyph on the line.
    pub fn advance(&mut self, w0: f64, is_single_byte_space: bool) {
        let tx = (w0 * self.font_size
            + self.char_spacing
            + if is_single_byte_space {
                self.word_spacing
            } else {
                0.0
            })
            * self.horizontal_scale;
        self.text_matrix = Matrix::translate(tx, 0.0).then(self.text_matrix);
    }

    /// Apply a `TJ` positioning adjustment, in thousandths of a text-space unit.
    ///
    /// The sign is inverted: a positive number moves *left*.
    pub fn adjust(&mut self, amount_thousandths: f64) {
        let tx = -amount_thousandths / 1000.0 * self.font_size * self.horizontal_scale;
        self.text_matrix = Matrix::translate(tx, 0.0).then(self.text_matrix);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    /// Decision #105: a colour is near another with as many components, each within five
    /// thousandths; a colour this reader does not know is near nothing.
    #[test]
    fn a_colour_a_few_thousandths_off_is_near() {
        let rgb = |r, g, b| Fill {
            components: [r, g, b, 0],
            count: 3,
        };
        assert!(rgb(392, 718, 800).near(rgb(394, 717, 801)));
        assert!(rgb(0, 300, 800).near(rgb(5, 295, 805)));
        assert!(!rgb(0, 300, 800).near(rgb(6, 300, 800)));
        let gray = Fill {
            components: [0; 4],
            count: 1,
        };
        assert!(!gray.near(rgb(0, 0, 0)));
        assert!(!Fill::UNKNOWN.near(Fill::UNKNOWN));
    }

    /// The three ways a page can specify 10pt text must all measure 10pt.
    ///
    /// This is the ink-box defect as a unit test. A producer may put the type size in the `Tf`
    /// operand, in the text matrix, or in the CTM, and the three draw identical pages. The ink box
    /// used to scale ascent and descent by the operand alone, so the second and third forms
    /// measured 1pt tall against the first's 10pt — while the *width* of the same rectangle was
    /// already carried through the CTM.
    #[test]
    fn one_em_renders_the_same_however_the_page_spells_it() {
        let ten = Matrix::new(10.0, 0.0, 0.0, 10.0, 0.0, 0.0);

        // (a) size in the Tf operand.
        let a = TextState {
            font_size: 10.0,
            ..Default::default()
        };
        let a_scale = a.rendering_matrix(Matrix::IDENTITY).y_scale();

        // (b) Tf 1, size carried in the text matrix — doc 19 §2's population.
        let b = TextState {
            font_size: 1.0,
            text_matrix: ten,
            ..Default::default()
        };
        let b_scale = b.rendering_matrix(Matrix::IDENTITY).y_scale();

        // (c) Tf 1, size carried in the CTM.
        let c = TextState {
            font_size: 1.0,
            ..Default::default()
        };
        let c_scale = c.rendering_matrix(ten).y_scale();

        assert!(approx(a_scale, 10.0), "Tf-carried: got {a_scale}");
        assert!(approx(b_scale, 10.0), "matrix-carried: got {b_scale}");
        assert!(approx(c_scale, 10.0), "CTM-carried: got {c_scale}");

        // The operand alone is what the old code used, and it is wrong on two of the three.
        assert!(
            approx(b.font_size, 1.0) && approx(c.font_size, 1.0),
            "the Tf operand is 1 on both, which is why it could not be the scale"
        );
    }

    /// `y_scale` is to a vertical length what `x_scale` is to an advance.
    #[test]
    fn y_scale_matches_x_scale_on_a_uniform_matrix() {
        let m = Matrix::new(3.0, 0.0, 0.0, 3.0, 7.0, 9.0);
        assert!(approx(m.x_scale(), 3.0));
        assert!(approx(m.y_scale(), 3.0));

        // Non-uniform: the two axes must not borrow each other's factor.
        let n = Matrix::new(2.0, 0.0, 0.0, 5.0, 0.0, 0.0);
        assert!(approx(n.x_scale(), 2.0), "x borrowed y");
        assert!(approx(n.y_scale(), 5.0), "y borrowed x");
    }

    /// A vector moves as the difference of two points does, and no more.
    #[test]
    fn apply_linear_is_apply_without_the_translation() {
        let m = Matrix::new(2.0, 3.0, 5.0, 7.0, 11.0, 13.0);
        let (ox, oy) = m.apply(0.0, 0.0);
        for (x, y) in [(1.0, 0.0), (0.0, 1.0), (4.0, -9.0), (-17.0, 23.0)] {
            let (px, py) = m.apply(x, y);
            assert_eq!(m.apply_linear(x, y), (px - ox, py - oy), "({x}, {y})");
        }
    }

    #[test]
    fn identity_is_neutral() {
        let m = Matrix::new(2.0, 0.0, 0.0, 3.0, 4.0, 5.0);
        assert_eq!(m.then(Matrix::IDENTITY), m);
        assert_eq!(Matrix::IDENTITY.then(m), m);
    }

    #[test]
    fn translation_composes_in_pdf_order() {
        // Apply a translation, then a scale: the translation is scaled too.
        let t = Matrix::translate(10.0, 20.0);
        let s = Matrix::new(2.0, 0.0, 0.0, 2.0, 0.0, 0.0);
        let m = t.then(s);
        let (x, y) = m.apply(0.0, 0.0);
        assert!(approx(x, 20.0) && approx(y, 40.0));
    }

    #[test]
    fn td_offsets_from_the_line_start_not_the_current_position() {
        let mut ts = TextState::default();
        ts.next_line_offset(72.0, 100.0);
        assert!(approx(ts.text_matrix.e, 72.0) && approx(ts.text_matrix.f, 100.0));

        // A second Td is relative to the LINE matrix, so the x resets rather than accumulating
        // from wherever the last glyph left off.
        ts.advance(0.5, false); // moves the text matrix only
        ts.next_line_offset(0.0, -36.0);
        assert!(
            approx(ts.text_matrix.e, 72.0),
            "x returns to the line origin, got {}",
            ts.text_matrix.e
        );
        assert!(approx(ts.text_matrix.f, 64.0));
    }

    #[test]
    fn t_star_moves_down_by_the_leading() {
        let mut ts = TextState {
            leading: 14.0,
            ..Default::default()
        };
        ts.next_line_offset(10.0, 100.0);
        ts.next_line();
        assert!(approx(ts.text_matrix.f, 86.0));
        assert!(approx(ts.text_matrix.e, 10.0));
    }

    /// `Tz` scales the advance. pdf-inspector implements none of this.
    #[test]
    fn horizontal_scaling_multiplies_the_advance() {
        let base = {
            let mut ts = TextState {
                font_size: 10.0,
                ..Default::default()
            };
            ts.advance(0.5, false);
            ts.text_matrix.e
        };
        assert!(approx(base, 5.0));

        let scaled = {
            let mut ts = TextState {
                font_size: 10.0,
                horizontal_scale: 0.5,
                ..Default::default()
            };
            ts.advance(0.5, false);
            ts.text_matrix.e
        };
        assert!(
            approx(scaled, 2.5),
            "Tz 50 should halve the advance, got {scaled}"
        );
    }

    #[test]
    fn horizontal_scaling_also_multiplies_the_spacing_terms() {
        // The common mistake is scaling only the glyph width. Tc and Tw are inside the bracket.
        let mut ts = TextState {
            font_size: 10.0,
            char_spacing: 2.0,
            horizontal_scale: 2.0,
            ..Default::default()
        };
        ts.advance(0.5, false);
        // ((0.5 * 10) + 2) * 2 = 14
        assert!(approx(ts.text_matrix.e, 14.0), "got {}", ts.text_matrix.e);
    }

    #[test]
    fn word_spacing_applies_only_to_a_single_byte_space() {
        let mut with = TextState {
            font_size: 10.0,
            word_spacing: 5.0,
            ..Default::default()
        };
        with.advance(0.5, true);
        assert!(approx(with.text_matrix.e, 10.0));

        let mut without = TextState {
            font_size: 10.0,
            word_spacing: 5.0,
            ..Default::default()
        };
        without.advance(0.5, false);
        assert!(approx(without.text_matrix.e, 5.0));
    }

    #[test]
    fn tj_adjustments_move_left_for_positive_values() {
        let mut ts = TextState {
            font_size: 10.0,
            ..Default::default()
        };
        ts.adjust(1000.0);
        assert!(approx(ts.text_matrix.e, -10.0), "positive TJ moves left");

        let mut ts2 = TextState {
            font_size: 10.0,
            ..Default::default()
        };
        ts2.adjust(-500.0);
        assert!(approx(ts2.text_matrix.e, 5.0), "negative TJ opens a gap");
    }

    #[test]
    fn tj_adjustments_are_scaled_by_tz_too() {
        let mut ts = TextState {
            font_size: 10.0,
            horizontal_scale: 0.5,
            ..Default::default()
        };
        ts.adjust(-1000.0);
        assert!(approx(ts.text_matrix.e, 5.0), "got {}", ts.text_matrix.e);
    }

    #[test]
    fn bt_resets_both_matrices() {
        let mut ts = TextState::default();
        ts.set_matrix(Matrix::new(1.0, 0.0, 0.0, 1.0, 50.0, 60.0));
        ts.begin_text();
        assert_eq!(ts.text_matrix, Matrix::IDENTITY);
        assert_eq!(ts.line_matrix, Matrix::IDENTITY);
    }

    #[test]
    fn the_rendering_matrix_carries_font_size_and_scale() {
        let ts = TextState {
            font_size: 24.0,
            horizontal_scale: 0.5,
            ..Default::default()
        };
        let m = ts.rendering_matrix(Matrix::IDENTITY);
        assert!(approx(m.a, 12.0), "font size times Tz");
        assert!(approx(m.d, 24.0), "vertical scale is unaffected by Tz");
    }

    #[test]
    fn rise_lifts_the_baseline() {
        let ts = TextState {
            font_size: 10.0,
            rise: 3.0,
            ..Default::default()
        };
        let m = ts.rendering_matrix(Matrix::IDENTITY);
        assert!(approx(m.f, 3.0));
    }
}
