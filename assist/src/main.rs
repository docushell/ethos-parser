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
use hayro::{render, RenderCache, RenderSettings};
use image::{imageops, ImageFormat, RgbImage};

/// What renders the pages a model reads: this binary, hayro, and the page rule. It moves whenever
/// any of the three would change a page's pixels.
pub const RENDERER: &str = "ethos-parser-assist 0.1.0; hayro 0.7.1; pages-400dpi-5mp-v1";
/// The one request and reply format this build sends and reads.
pub const REQUEST: &str = "lightonocr-3-grounding-v1";

const MAX_DPI: f64 = 400.0;
const MAX_PIXELS: f64 = 5_000_000.0;

fn identity() -> String {
    format!(
        "{{\"assist\":\"ethos-parser-assist\",\"version\":\"{}\",\"renderer\":\"{RENDERER}\",\"request\":\"{REQUEST}\"}}",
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
fn render_page(pdf: &Pdf, number: usize) -> Result<Rendered, String> {
    unpanicked(number, || render_unguarded(pdf, number))
}

/// `f`'s result, or an error naming page `number` where `f` panicked.
fn unpanicked<T>(number: usize, f: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f))
        .unwrap_or_else(|_| Err(format!("page {number}: the renderer failed on this page")))
}

fn render_unguarded(pdf: &Pdf, number: usize) -> Result<Rendered, String> {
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
    let pixmap = render(
        page,
        &RenderCache::new(),
        &InterpreterSettings::default(),
        &settings,
    );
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
    Ok(Rendered {
        dpi,
        points: [centi(w), centi(h)],
        width: img.width(),
        height: img.height(),
        png,
    })
}

const USAGE: &str = "usage: ethos-parser-assist identity | ask SERVER FILE PAGES [MODEL] <PDF \
                     | check SERVER [MODEL] | render PDF PAGE OUT.png";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    let argv: Vec<&str> = args.iter().skip(1).map(String::as_str).collect();
    let result = match argv.as_slice() {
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
        ["render", pdf, page, out] => match page.parse::<usize>() {
            Ok(number) => std::fs::read(pdf)
                .map_err(|e| format!("{pdf}: {e}"))
                .and_then(|data| Pdf::new(data).map_err(|e| format!("not read as a PDF: {e:?}")))
                .and_then(|doc| render_page(&doc, number))
                .and_then(|page| {
                    std::fs::write(out, &page.png).map_err(|e| format!("{out}: {e}"))?;
                    println!("{} {} {}", page.dpi, page.width, page.height);
                    Ok(())
                }),
            Err(_) => Err(format!("PAGE is a page number from 1, not `{page}`")),
        },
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

    /// **A page renders the same bytes on every CPU, or this names each page that does not.**
    /// vello_cpu picks its SIMD path at run time (NEON, AVX2, SSE4.2 or none), so pixels could
    /// differ between machines, and a page read from its pixels must read the same everywhere
    /// (decision #199 measures this before that lane is built). `tests/data/renders.txt` holds
    /// each page's PNG digest as rendered on Apple silicon: page 1 of every PDF under `fixtures/`,
    /// and pages 1 to 5 of the gate documents. CI's `assist-platforms` runs this on Linux x86-64
    /// and arm64, Windows x86-64 and macOS on both. `ETHOS_ASSIST_BLESS=1` writes the file again.
    #[test]
    fn pages_render_the_same_bytes_on_every_cpu() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let line = |file: &str, page: usize| {
            let got = std::fs::read(root.join(file))
                .map_err(|e| e.to_string())
                .and_then(|d| Pdf::new(d).map_err(|e| format!("{e:?}")))
                .and_then(|pdf| render_page(&pdf, page));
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
