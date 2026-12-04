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

//! `ethos-parser-assist`: the assist lane's own process (`assist/README.md`).
//!
//! ```text
//! ethos-parser-assist identity                         this build's identity, one JSON line
//! ethos-parser-assist ask SERVER FILE PAGES [MODEL] <PDF   pages PAGES asked; replies to FILE
//! ethos-parser-assist check SERVER [MODEL]             is SERVER ready for the lane?
//! ethos-parser-assist render PDF PAGE OUT.png          page PAGE (from 1) as a PNG; prints `dpi width height`
//! ethos-parser-assist render --without-images PDF PAGE OUT.png
//!                                                      the same, every image left out
//! ```
//!
//! `ask` and `check` reach SERVER through the system `curl` and nothing else
//! (`docs/37-ASSIST-TRANSPORT.md`).
//!
//! A page is rendered with hayro by decision #123's rule, which rendered it with Ghostscript: dpi =
//! min(400, floor(sqrt(5e6 / inches))), the inches from the page's size in whole points; pixel
//! sizes rounded as Ghostscript rounds them (hayro floors); a page still over 5e6 pixels shrunk
//! with Lanczos. hayro renders the CropBox, intersected with the MediaBox and rotated. White
//! background, written as an RGB PNG.
//!
//! `--without-images` draws text and vector graphics only, so the bytes are the same on every CPU
//! (decision #199); a page with a Type3 glyph drawn as an image is refused, since that glyph is
//! text the render would leave out.

mod ask;
mod check;
mod digest;
mod json;
mod transport;

use std::path::Path;
use std::process::ExitCode;

use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::Pdf;
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::{render, render_without_images, RenderCache, RenderSettings};
use image::{imageops, ImageFormat, RgbImage};

/// What renders the pages a model reads: this binary, hayro, and the page rule. It moves whenever
/// any of the three would change a page's pixels.
pub const RENDERER: &str = "ethos-parser-assist 0.1.0; hayro 0.7.1; pages-400dpi-5mp-v1";
/// What renders a page `render --without-images` draws, which the engine reads whole when its text
/// did not decode (decision #199): this binary, the vendored hayro's image-free render, and the
/// page rule. It moves whenever any of them would change a page's pixels.
pub const RENDERER_WITHOUT_IMAGES: &str =
    "ethos-parser-assist 0.1.0; hayro 0.7.1 without images; pages-400dpi-5mp-v1";
/// The one request and reply format this build sends and reads.
pub const REQUEST: &str = "lightonocr-3-grounding-v1";

const MAX_DPI: f64 = 400.0;
const MAX_PIXELS: f64 = 5_000_000.0;

fn identity() -> String {
    format!(
        "{{\"assist\":\"ethos-parser-assist\",\"version\":\"{}\",\"renderer\":\"{RENDERER}\",\"request\":\"{REQUEST}\",\"renderer_without_images\":\"{RENDERER_WITHOUT_IMAGES}\"}}",
        env!("CARGO_PKG_VERSION")
    )
}

/// The page rule for a page of `w` x `h` points as hayro measures it: the dpi, hayro's scale, and
/// the pixel size. `None` when the size is not one hayro can render (empty, or past `u16`).
fn page_size(w: f32, h: f32) -> Option<(u32, f32, u16, u16)> {
    let inches = ((w as f64).round() / 72.0) * ((h as f64).round() / 72.0);
    let dpi = MAX_DPI.min((MAX_PIXELS / inches).sqrt().floor());
    let scale = (dpi / 72.0) as f32;
    let px = |v: f32| {
        let r = ((v * scale) as f64).round();
        (1.0..=f64::from(u16::MAX)).contains(&r).then_some(r as u16)
    };
    Some((dpi as u32, scale, px(w)?, px(h)?))
}

/// What a render draws.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Draw {
    /// Everything hayro draws: the pages a model reads (`ask`, `check`) and `render` writes.
    Everything,
    /// Text and vector graphics, with every image left out. hayro's image decoders and resampler
    /// pick SIMD paths by CPU, and its vector drawing gives the same bytes everywhere, so this
    /// does too (decision #199). A page whose Type3 glyphs draw images is refused: those glyphs
    /// are text the render would leave out.
    WithoutImages,
}

/// A page drawn by the page rule.
pub struct Rendered {
    pub dpi: u32,
    /// The rendered box's width and height in centipoints: the CropBox, intersected with the
    /// MediaBox and rotated, as hayro draws it.
    pub points: [i64; 2],
    pub width: u32,
    pub height: u32,
    /// The image, as `render` writes it and `ask` sends it.
    pub png: Vec<u8>,
}

/// Page `number` (from 1) of `pdf`, by the page rule. A panic inside the renderer (hayro's
/// JPEG 2000 decoder divides by zero on one ParseBench page) is this page's failure, not the
/// run's: it comes back as an error naming the page.
fn render_page(pdf: &Pdf, number: usize, draw: Draw) -> Result<Rendered, Unrendered> {
    match unpanicked(number, || render_unguarded(pdf, number, draw)) {
        Ok(Ok(page)) => Ok(page),
        Ok(Err(images)) => Err(Unrendered {
            message: format!(
                "page {number}: its Type3 glyphs draw {images} image(s), which a render without \
                 images leaves out, so text on the page would be missing"
            ),
            type3_images: true,
        }),
        Err(message) => Err(message.into()),
    }
}

/// Why a page was not drawn.
#[derive(Debug, PartialEq)]
pub struct Unrendered {
    pub message: String,
    /// A render without images refused the page because its Type3 glyphs draw images, which it
    /// would leave out: `render` exits 4 on it (decision #199).
    pub type3_images: bool,
}

impl From<Unrendered> for String {
    fn from(u: Unrendered) -> Self {
        u.message
    }
}

impl From<String> for Unrendered {
    fn from(message: String) -> Self {
        Self {
            message,
            type3_images: false,
        }
    }
}

impl std::fmt::Display for Unrendered {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

/// `f`'s result, or an error naming page `number` where `f` panicked.
fn unpanicked<T>(number: usize, f: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f))
        .unwrap_or_else(|_| Err(format!("page {number}: the renderer failed on this page")))
}

/// The page drawn, or the images its Type3 glyphs draw where a render without images would leave
/// them out.
fn render_unguarded(pdf: &Pdf, number: usize, draw: Draw) -> Result<Result<Rendered, u32>, String> {
    let pages = pdf.pages();
    let page = number
        .checked_sub(1)
        .and_then(|i| pages.get(i))
        .ok_or_else(|| format!("no page {number}: the document has {}", pages.len()))?;
    let (w, h) = page.render_dimensions();
    let (dpi, scale, width, height) =
        page_size(w, h).ok_or_else(|| format!("page {number} is {w} x {h} pt: no pixel size"))?;
    let settings = RenderSettings {
        x_scale: scale,
        y_scale: scale,
        width: Some(width),
        height: Some(height),
        bg_color: WHITE,
    };
    let (cache, interpreter) = (RenderCache::new(), InterpreterSettings::default());
    let pixmap = match draw {
        Draw::Everything => render(page, &cache, &interpreter, &settings),
        Draw::WithoutImages => match render_without_images(page, &cache, &interpreter, &settings) {
            (pixmap, 0) => pixmap,
            (_, n) => return Ok(Err(n)),
        },
    };
    let (pw, ph) = (u32::from(pixmap.width()), u32::from(pixmap.height()));
    // On an opaque background premultiplied RGBA is straight RGBA: alpha is dropped.
    let rgb = pixmap
        .data_as_u8_slice()
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|&[r, g, b, _]| [r, g, b])
        .collect();
    let mut img = RgbImage::from_raw(pw, ph, rgb).ok_or("hayro's pixmap is not its size")?;
    if f64::from(pw) * f64::from(ph) > MAX_PIXELS {
        let s = (MAX_PIXELS / (f64::from(pw) * f64::from(ph))).sqrt();
        let (sw, sh) = ((f64::from(pw) * s) as u32, (f64::from(ph) * s) as u32);
        img = imageops::resize(&img, sw, sh, imageops::FilterType::Lanczos3);
    }
    let mut png = Vec::new();
    img.write_to(&mut std::io::Cursor::new(&mut png), ImageFormat::Png)
        .map_err(|e| format!("page {number}: {e}"))?;
    let centi = |v: f32| (f64::from(v) * 100.0).round() as i64;
    Ok(Ok(Rendered {
        dpi,
        points: [centi(w), centi(h)],
        width: img.width(),
        height: img.height(),
        png,
    }))
}

const USAGE: &str = "usage: ethos-parser-assist identity | ask SERVER FILE PAGES [MODEL] <PDF \
                     | check SERVER [MODEL] | render [--without-images] PDF PAGE OUT.png (PDF or \
                     OUT.png `-`: stdin, stdout)";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    let argv: Vec<&str> = args.iter().skip(1).map(String::as_str).collect();
    let result: Result<(), String> = match argv.as_slice() {
        ["identity"] => {
            println!("{}", identity());
            Ok(())
        }
        ["ask", server, file, pages, model @ ..] if model.len() <= 1 => {
            return match ask::ask(server, Path::new(file), pages, model.first().copied()) {
                Ok(0) => ExitCode::SUCCESS,
                // Done, but some pages were not rendered: they are not in FILE.
                Ok(_) => ExitCode::from(3),
                Err(stop) => {
                    eprintln!("ethos-parser-assist: {}", stop.message);
                    ExitCode::from(stop.code)
                }
            };
        }
        ["check", server, model @ ..] if model.len() <= 1 => {
            return ExitCode::from(check::check(server, model.first().copied()));
        }
        ["render", rest @ ..] => {
            let done = match rest {
                [pdf, page, out] => render_to(pdf, page, out, Draw::Everything),
                ["--without-images", pdf, page, out] => {
                    render_to(pdf, page, out, Draw::WithoutImages)
                }
                _ => {
                    eprintln!("{USAGE}");
                    return ExitCode::from(2);
                }
            };
            return match done {
                Ok(()) => ExitCode::SUCCESS,
                Err(e) => {
                    eprintln!("ethos-parser-assist: {e}");
                    // Decision #199: the engine reads this one refusal by its code.
                    ExitCode::from(if e.type3_images { 4 } else { 1 })
                }
            };
        }
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("ethos-parser-assist: {e}");
            ExitCode::from(1)
        }
    }
}

/// `render`: page `page` of `pdf`, drawn as `draw` says, written to `out`. A PDF `-` is read from
/// stdin, and an OUT `-` is the PNG on stdout and nothing else, as the engine reads a page it draws
/// (decision #199).
fn render_to(pdf: &str, page: &str, out: &str, draw: Draw) -> Result<(), Unrendered> {
    let number = page
        .parse::<usize>()
        .map_err(|_| format!("PAGE is a page number from 1, not `{page}`"))?;
    let data = if pdf == "-" {
        let mut data = Vec::new();
        std::io::Read::read_to_end(&mut std::io::stdin(), &mut data)
            .map_err(|e| format!("stdin: {e}"))?;
        data
    } else {
        std::fs::read(pdf).map_err(|e| format!("{pdf}: {e}"))?
    };
    let doc = Pdf::new(data).map_err(|e| format!("not read as a PDF: {e:?}"))?;
    let page = render_page(&doc, number, draw)?;
    if out == "-" {
        let mut stdout = std::io::stdout().lock();
        std::io::Write::write_all(&mut stdout, &page.png)
            .and_then(|()| std::io::Write::flush(&mut stdout))
            .map_err(|e| format!("stdout: {e}"))?;
    } else {
        std::fs::write(out, &page.png).map_err(|e| format!("{out}: {e}"))?;
        println!("{} {} {}", page.dpi, page.width, page.height);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A panic in the renderer is the page's error, and a result passes through untouched.
    #[test]
    fn a_renderer_panic_is_the_page_error() {
        let caught: Result<u8, String> = unpanicked(7, || panic!("divide by zero"));
        assert_eq!(
            caught,
            Err("page 7: the renderer failed on this page".into())
        );
        assert_eq!(unpanicked(7, || Ok(1u8)), Ok(1));
        assert_eq!(
            unpanicked::<u8>(7, || Err("no page 7".into())),
            Err("no page 7".into())
        );
    }

    /// The renderer's name moves with what renders: this package's version and hayro's locked one.
    #[test]
    fn the_renderer_names_this_build() {
        let lock = include_str!("../Cargo.lock");
        let hayro = lock
            .split("[[package]]")
            .find_map(|p| p.strip_prefix("\nname = \"hayro\"\nversion = \""))
            .and_then(|v| v.split('"').next())
            .expect("Cargo.lock locks hayro");
        assert_eq!(
            RENDERER,
            format!(
                "ethos-parser-assist {}; hayro {hayro}; pages-400dpi-5mp-v1",
                env!("CARGO_PKG_VERSION")
            )
        );
        assert!(identity().contains(&format!("\"renderer\":\"{RENDERER}\"")));
        assert_eq!(
            RENDERER_WITHOUT_IMAGES,
            format!(
                "ethos-parser-assist {}; hayro {hayro} without images; pages-400dpi-5mp-v1",
                env!("CARGO_PKG_VERSION")
            )
        );
        assert!(identity().contains(&format!(
            "\"renderer_without_images\":\"{RENDERER_WITHOUT_IMAGES}\""
        )));
    }

    /// NOTICE, which every release archive carries, lists exactly the crates `Cargo.lock` locks.
    #[test]
    fn notice_lists_every_locked_crate() {
        let locked: std::collections::BTreeSet<String> = include_str!("../Cargo.lock")
            .split("[[package]]")
            .skip(1)
            .filter_map(|p| {
                let field = |k: &str| p.lines().find_map(|l| l.strip_prefix(k)?.strip_suffix('"'));
                Some(format!(
                    "{}@{}",
                    field("name = \"")?,
                    field("version = \"")?
                ))
            })
            .filter(|c| !c.starts_with("ethos-parser-assist@"))
            .collect();
        let (_, list) = include_str!("../../NOTICE")
            .split_once("Every crate assist/Cargo.lock locks")
            .expect("NOTICE lists the assist binary's crates");
        let listed = list
            .split("\n---")
            .next()
            .unwrap_or_default()
            .lines()
            .filter_map(|l| l.strip_prefix("  ")?.split_once("  "))
            .map(|(c, _)| c.to_string())
            .collect();
        assert_eq!(locked, listed);
    }

    /// **A page rendered without images has the same bytes on every CPU, or this names each page
    /// that does not.** vello_cpu, hayro's image decoders and its resampler pick SIMD paths at run
    /// time, and a page read from its pixels must read the same everywhere (decision #199). With
    /// images drawn, three fixture pages moved on x86-64 (PR #81); without them, none did.
    /// `tests/data/renders.txt` holds each page's PNG digest as rendered on Apple silicon: page 1
    /// of every PDF under `fixtures/`, and pages 1 to 5 of the gate documents. CI's
    /// `assist-platforms` runs this on Linux x86-64 and arm64, Windows x86-64 and macOS on both.
    /// `ETHOS_ASSIST_BLESS=1` writes the file again.
    #[test]
    fn pages_render_the_same_bytes_on_every_cpu() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let line = |file: &str, page: usize| {
            let got = std::fs::read(root.join(file))
                .map_err(|e| e.to_string())
                .and_then(|d| Pdf::new(d).map_err(|e| format!("{e:?}")))
                .and_then(|pdf| render_page(&pdf, page, Draw::WithoutImages).map_err(String::from));
            match got {
                Ok(r) => format!(
                    "{} {page} {} {}x{} {file}",
                    digest::sha256(&r.png),
                    r.dpi,
                    r.width,
                    r.height
                ),
                Err(_) => format!("refused {page} - - {file}"),
            }
        };
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/renders.txt");
        if std::env::var_os("ETHOS_ASSIST_BLESS").is_some() {
            let mut pdfs = Vec::new();
            let mut dirs = vec![root.join("fixtures")];
            while let Some(dir) = dirs.pop() {
                for entry in std::fs::read_dir(dir).unwrap() {
                    let p = entry.unwrap().path();
                    if p.is_dir() {
                        dirs.push(p);
                    } else if p.extension().is_some_and(|e| e == "pdf") {
                        let rel = p.strip_prefix(&root).unwrap().to_str().unwrap();
                        pdfs.push(rel.replace('\\', "/"));
                    }
                }
            }
            pdfs.sort();
            let mut out = String::new();
            for file in &pdfs {
                let pages = match file.starts_with("fixtures/gate/") {
                    true => Pdf::new(std::fs::read(root.join(file)).unwrap())
                        .map_or(1, |pdf| pdf.pages().len().clamp(1, 5)),
                    false => 1,
                };
                for page in 1..=pages {
                    out += &(line(file, page) + "\n");
                }
            }
            std::fs::write(&path, out).unwrap();
        }
        let want = std::fs::read_to_string(&path).unwrap();
        let moved: Vec<String> = want
            .lines()
            .filter_map(|w| {
                let f: Vec<&str> = w.splitn(5, ' ').collect();
                let got = line(f[4], f[1].parse().unwrap());
                (got != w).then(|| format!("want {w}\n got {got}"))
            })
            .collect();
        let total = want.lines().count();
        assert!(total > 100, "{total} pages listed");
        assert!(
            moved.is_empty(),
            "{} of {total} pages rendered other bytes on this CPU:\n{}",
            moved.len(),
            moved.join("\n")
        );
    }

    /// A one-page PDF that shows `aaa` in a Type3 font whose glyph `a` is drawn by `glyph`, with
    /// `/Im1`, a 2 x 2 image mask, among the font's resources.
    fn type3_pdf(glyph: &str) -> Vec<u8> {
        let objects = [
            "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] \
             /Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>"
                .into(),
            "<< /Type /Font /Subtype /Type3 /FontBBox [0 0 1 1] /FontMatrix [1 0 0 1 0 0] \
             /CharProcs << /a 6 0 R >> /Encoding << /Type /Encoding /Differences [97 /a] >> \
             /FirstChar 97 /LastChar 97 /Widths [1.2] /Resources << /XObject << /Im1 7 0 R >> >> >>"
                .into(),
            stream("BT /F1 40 Tf 20 30 Td (aaa) Tj ET"),
            stream(glyph),
            "<< /Type /XObject /Subtype /Image /Width 2 /Height 2 /ImageMask true \
             /BitsPerComponent 1 /Filter /ASCIIHexDecode /Length 5 >>\nstream\n0000>\nendstream"
                .into(),
        ];
        pdf_of(&objects)
    }

    /// A PDF of `objects`, numbered from 1, the first its catalog.
    fn pdf_of(objects: &[String]) -> Vec<u8> {
        let mut pdf = b"%PDF-1.7\n".to_vec();
        let mut offsets = Vec::new();
        for (i, body) in objects.iter().enumerate() {
            offsets.push(pdf.len());
            pdf.extend(format!("{} 0 obj\n{body}\nendobj\n", i + 1).bytes());
        }
        let xref = pdf.len();
        pdf.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).bytes());
        for o in offsets {
            pdf.extend(format!("{o:010} 00000 n \n").bytes());
        }
        let trailer = format!("<< /Size {} /Root 1 0 R >>", objects.len() + 1);
        pdf.extend(format!("trailer\n{trailer}\nstartxref\n{xref}\n%%EOF\n").bytes());
        pdf
    }

    fn stream(content: &str) -> String {
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        )
    }

    /// Whether any pixel of the PNG is not white.
    fn inked(png: &[u8]) -> bool {
        let img = image::load_from_memory(png).unwrap().to_rgb8();
        img.pixels().any(|p| p.0 != [255, 255, 255])
    }

    /// **A Type3 glyph drawn as an image is text a render without images would leave out, so the
    /// page is refused**, whether the glyph draws an inline image or an image XObject. A Type3
    /// glyph drawn as a path is drawn, and the full render draws both.
    #[test]
    fn a_type3_glyph_drawn_as_an_image_refuses_a_render_without_images() {
        let inline = "1.2 0 0 0 1 1 d1 q 1 0 0 1 0 0 cm BI /W 2 /H 2 /IM true /BPC 1 /F /AHx ID \
                      0000> EI Q";
        let xobject = "1.2 0 0 0 1 1 d1 q 1 0 0 1 0 0 cm /Im1 Do Q";
        for glyph in [inline, xobject] {
            let pdf = Pdf::new(type3_pdf(glyph)).unwrap();
            let refused = render_page(&pdf, 1, Draw::WithoutImages).err();
            assert_eq!(
                refused,
                Some(Unrendered {
                    message: "page 1: its Type3 glyphs draw 3 image(s), which a render without \
                              images leaves out, so text on the page would be missing"
                        .into(),
                    type3_images: true,
                }),
                "{glyph}"
            );
            let full = render_page(&pdf, 1, Draw::Everything).unwrap();
            assert!(
                inked(&full.png),
                "{glyph}: the full render draws the glyphs"
            );
        }
        let path = Pdf::new(type3_pdf("1.2 0 0 0 1 1 d1 0 0 1 1 re f")).unwrap();
        let drawn = render_page(&path, 1, Draw::WithoutImages).unwrap();
        assert!(inked(&drawn.png), "a glyph drawn as a path is drawn");
    }

    /// **A Type3 glyph whose soft mask draws an image is refused even where the page drew that
    /// mask first** (PR 83's review). The page fills a square through the mask where the glyph
    /// will stand, then shows the glyph, which fills through the same mask: a cached mask would
    /// hide the image the glyph's mask leaves out.
    #[test]
    fn a_type3_glyphs_soft_mask_is_counted_after_the_page_drew_it() {
        let group = "q 1 0 0 1 0 0 cm /Im1 Do Q";
        let objects = [
            "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] \
             /Resources << /Font << /F1 4 0 R >> /ExtGState << /G 8 0 R >> >> /Contents 5 0 R >>"
                .into(),
            "<< /Type /Font /Subtype /Type3 /FontBBox [0 0 1 1] /FontMatrix [1 0 0 1 0 0] \
             /CharProcs << /a 6 0 R >> /Encoding << /Type /Encoding /Differences [97 /a] >> \
             /FirstChar 97 /LastChar 97 /Widths [1.2] /Resources << /ExtGState << /G 8 0 R >> >> >>"
                .into(),
            stream("q 40 0 0 40 20 30 cm /G gs 0 0 1 1 re f Q BT /F1 40 Tf 20 30 Td (a) Tj ET"),
            stream("1.2 0 0 0 1 1 d1 /G gs 0 0 1 1 re f"),
            "<< /Type /XObject /Subtype /Image /Width 2 /Height 2 /ColorSpace /DeviceGray \
             /BitsPerComponent 8 /Filter /ASCIIHexDecode /Length 9 >>\nstream\nFFFFFFFF>\nendstream"
                .into(),
            "<< /Type /ExtGState /SMask 9 0 R >>".into(),
            "<< /Type /Mask /S /Luminosity /G 10 0 R >>".into(),
            format!(
                "<< /Type /XObject /Subtype /Form /BBox [0 0 1 1] \
                 /Group << /S /Transparency /CS /DeviceGray >> \
                 /Resources << /XObject << /Im1 7 0 R >> >> /Length {} >>\nstream\n{group}\n\
                 endstream",
                group.len()
            ),
        ];
        let pdf = Pdf::new(pdf_of(&objects)).unwrap();
        let refused = render_page(&pdf, 1, Draw::WithoutImages).err();
        assert!(
            refused.as_ref().is_some_and(|r| r.type3_images),
            "{refused:?}"
        );
    }

    /// Ghostscript's sizes for decision #123's pages, which hayro's floor would make 1 px short.
    #[test]
    fn sizes_are_rounded_as_ghostscript_rounds_them() {
        // US Letter and two A4s, as #123's Ghostscript run rendered them (571, 372 and 44 pages).
        assert_eq!(
            page_size(612.0, 792.0).map(|s| (s.0, s.2, s.3)),
            Some((231, 1964, 2541))
        );
        let a4 = page_size(595.28, 841.89).map(|s| (s.0, s.2, s.3));
        assert_eq!(a4, Some((227, 1877, 2654)));
        assert_eq!(
            page_size(595.0, 842.0).map(|s| (s.0, s.2, s.3)),
            Some((227, 1876, 2655))
        );
        // Small pages stop at 400 dpi; nothing renders at no size.
        assert_eq!(
            page_size(72.0, 72.0).map(|s| (s.0, s.2, s.3)),
            Some((400, 400, 400))
        );
        assert_eq!(page_size(0.0, 792.0), None);
        assert_eq!(page_size(f32::NAN, 792.0), None);
    }
}
