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

//! **Strikeout and underline from the lines a page draws through and under its runs** — part of
//! `ethos_parser_core::OBSERVATION_RULE_V5` (decision #154).
//!
//! A PDF has no strikeout or underline: a word processor draws each as a thin line, stroked or
//! painted as a thin rectangle, over or under the glyphs. A line marks a run where it is:
//!
//! 1. **thin and level** — a stroked horizontal segment, or a painted rectangle no taller than a
//!    fifth of the run's em (a highlight behind a word is a rectangle, and not thin);
//! 2. **in the run's band** — through it, between [`STRIKE_LOW`] and [`STRIKE_HIGH`] of an em above
//!    its baseline, for a strikeout; under it, from its baseline to [`UNDER_DEPTH`] of an em below,
//!    for an underline;
//! 3. **across the run** — over three quarters of the run's width;
//! 4. **under the text it marks along its length** — no stretch of it longer than an em, at its
//!    ends or between two runs, marks no run, so a table's rule under a row, a running head's rule
//!    under its title and its folio, marks nothing;
//! 5. **no box's edge** — no vertical line, stroked or painted, ends at either of its ends, so the
//!    bottom of a box around a field's value is no underline.
//!
//! A space between two runs one line marks carries the mark, so a struck phrase is one span. A
//! superscript or subscript is never struck: set off its line's baseline, its line's underline
//! crosses its middle.
//! **What it reads**: positions, ems and the page's own ink, nothing else. A mark is `Computed`;
//! the text is the document's, and the projections only wrap it in `~~` and `<u>`. A line through
//! part of a run marks none of it: a run is the grain, and no run is split.

use crate::latest::Latest;
use crate::nodes::TextRun;
use crate::stroke_ruled::{Rule, Upright};
use crate::tables::QuantRect;

/// A strikeout's band starts this many hundredths of an em above the baseline.
pub const STRIKE_LOW: i64 = 15;
/// And ends this many hundredths of an em above it.
pub const STRIKE_HIGH: i64 = 50;
/// An underline's band runs from the baseline down this many hundredths of an em.
pub const UNDER_DEPTH: i64 = 30;
/// A painted rectangle is a line where its height is at most this many hundredths of an em.
pub const MAX_THICKNESS: i64 = 20;
/// A line's end meets a vertical line within this many quanta: one point.
const END_TOLERANCE: i64 = 100;

/// A thin level line the page drew: its centre `y`, its ends, and its height where a painted
/// rectangle drew it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Stroke {
    pub y: i64,
    pub x0: i64,
    pub x1: i64,
    pub height: Option<i64>,
}

/// A vertical line the page drew: a stroked segment, or a painted rectangle taller than wide.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Post {
    pub x: i64,
    pub y0: i64,
    pub y1: i64,
}

/// The page's lines a mark can be read from, and the posts that make one a box's edge.
#[derive(Debug, Default)]
pub(crate) struct Ink {
    pub strokes: Vec<Stroke>,
    pub posts: Vec<Post>,
}

impl Ink {
    /// The page's stroked level `rules` and vertical `uprights`, and the `rects` it painted in a
    /// colour of its own (`white` are those that draw no line: a fill painted white, and an outline
    /// stroked white or dashed). A rule
    /// inside one of the `wide` bars a line stroked a point wide or more draws (decision #105) is
    /// as tall as its bar: a thick stroke painting a box is no thin line.
    pub(crate) fn of(
        rules: &[Rule],
        uprights: &[Upright],
        rects: &[QuantRect],
        white: &[QuantRect],
        wide: &[QuantRect],
    ) -> Self {
        let mut ink = Ink::default();
        // Sorted (review), so a rectangle is looked up, where reading every white one for each
        // rectangle was quadratic in a page's paths.
        let mut white: Vec<(i64, i64, i64, i64)> =
            white.iter().map(|w| (w.x0, w.y0, w.x1, w.y1)).collect();
        white.sort_unstable();
        // The bars from the last to the first, so the newest holding a rule is the first drawn:
        // reading every bar for each rule was quadratic in a page's strokes. An edge is quantized,
        // 2^53 at most each way, and exact as an `f64`.
        let mut bars = Latest::default();
        #[allow(clippy::cast_precision_loss)]
        for b in wide.iter().rev() {
            bars.push([b.x0 as f64, -(b.x1 as f64), b.y0 as f64, -(b.y1 as f64)]);
        }
        ink.strokes.extend(rules.iter().map(|r| {
            let (x0, x1) = (r.x0.min(r.x1), r.x0.max(r.x1));
            #[allow(clippy::cast_precision_loss)]
            let height = bars
                .last_at_most([x0 as f64, -(x1 as f64), r.y as f64, -(r.y as f64)])
                .map(|back| wide[wide.len() - 1 - back])
                .map(|b| b.y1 - b.y0);
            Stroke {
                y: r.y,
                x0,
                x1,
                height,
            }
        }));
        ink.posts.extend(uprights.iter().map(|u| Post {
            x: u.x,
            y0: u.y0.min(u.y1),
            y1: u.y0.max(u.y1),
        }));
        for r in rects
            .iter()
            .filter(|r| white.binary_search(&(r.x0, r.y0, r.x1, r.y1)).is_err())
        {
            let (w, h) = (r.x1 - r.x0, r.y1 - r.y0);
            if w > h {
                ink.strokes.push(Stroke {
                    y: (r.y0 + r.y1).div_euclid(2),
                    x0: r.x0,
                    x1: r.x1,
                    height: Some(h),
                });
            } else if h > w {
                ink.posts.push(Post {
                    x: (r.x0 + r.x1).div_euclid(2),
                    y0: r.y0,
                    y1: r.y1,
                });
            }
        }
        ink
    }
}

/// One run as the rule reads it, in content order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Seen {
    /// Inked, with a measured box and a rendered em: the box's `x0` and `x1` and the baseline `y`,
    /// all top-left quanta.
    Placed { x0: i64, x1: i64, y: i64, em: i64 },
    /// Whitespace: it carries a mark both runs either side of it on its line carry.
    Space,
    /// Inked, with no box or no em to read: never marked.
    Unread,
}

/// What a run is marked: struck through, underlined.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Marks {
    pub strike: bool,
    pub under: bool,
}

/// Each run's marks, in `seen`'s order.
pub(crate) fn marks(seen: &[Seen], ink: &Ink) -> Vec<Marks> {
    let mut out = vec![Marks::default(); seen.len()];
    let mut order: Vec<(i64, usize)> = (ink.strokes.iter().zip(boxed(&ink.strokes, &ink.posts)))
        .zip(0..)
        .filter(|&((_, boxed), _)| !boxed)
        .map(|((s, _), k)| (s.y, k))
        .collect();
    if order.is_empty() {
        return out;
    }
    // Swept down the page (review): a placed run can be marked by a stroke from the top of its
    // strikeout band to the foot of its underline band, in hundredths, and only by one spanning
    // its middle, since three quarters of it lie across the stroke. So the runs whose bands reach
    // the stroke at hand are held by `x0 + x1`, twice their middle, and a stroke reads those whose
    // middle it spans, where reading every run within the page's biggest em of it was quadratic
    // in a page's lines.
    let mut tops: Vec<(i64, i64, i64, usize)> = seen
        .iter()
        .zip(0..)
        .filter_map(|(run, i)| match *run {
            Seen::Placed { x0, x1, y, em } => Some((
                100 * y - STRIKE_HIGH * em,
                100 * y + UNDER_DEPTH * em,
                x0 + x1,
                i,
            )),
            _ => None,
        })
        .collect();
    tops.sort_unstable();
    order.sort_unstable();
    let mut held = std::collections::BTreeSet::<(i64, usize)>::new();
    // The runs held, by the foot of their bands.
    let mut feet = std::collections::BinaryHeap::new();
    let mut topped = 0;
    for (y, k) in order {
        while let Some(&(_, foot, middle, i)) = tops.get(topped).filter(|t| t.0 <= 100 * y) {
            // A band ending above this stroke ends above every stroke after it.
            if foot >= 100 * y {
                held.insert((middle, i));
                feet.push(std::cmp::Reverse((foot, middle, i)));
            }
            topped += 1;
        }
        while let Some(&std::cmp::Reverse((_, middle, i))) =
            feet.peek().filter(|f| f.0 .0 < 100 * y)
        {
            held.remove(&(middle, i));
            feet.pop();
        }
        let stroke = &ink.strokes[k];
        if stroke.x0 > stroke.x1 {
            continue;
        }
        let spanned = (2 * stroke.x0, 0)..=(2 * stroke.x1, usize::MAX);
        let near: Vec<usize> = held.range(spanned).map(|&(_, i)| i).collect();
        for strike in [true, false] {
            // The runs it lies across, in the band it marks.
            let across: Vec<(usize, i64, i64, i64)> = near
                .iter()
                .map(|&i| (i, &seen[i]))
                .filter_map(|(i, run)| match *run {
                    Seen::Placed { x0, x1, y, em }
                        if in_band(stroke, y, em, strike)
                            && stroke.height.is_none_or(|h| 100 * h <= MAX_THICKNESS * em)
                            && 4 * (stroke.x1.min(x1) - stroke.x0.max(x0)) >= 3 * (x1 - x0) =>
                    {
                        Some((i, x0, x1, em))
                    }
                    _ => None,
                })
                .collect();
            let Some(em) = across.iter().map(|a| a.3).max() else {
                continue;
            };
            // Under the text it marks along its length: no stretch of it longer than an em, at
            // its ends or between two runs, marks no run.
            let mut spans: Vec<(i64, i64)> = across.iter().map(|a| (a.1, a.2)).collect();
            spans.sort_unstable();
            let mut reach = stroke.x0;
            let mut gap = false;
            for (x0, x1) in spans {
                gap |= x0 - reach > em;
                reach = reach.max(x1);
            }
            if gap || stroke.x1 - reach > em {
                continue;
            }
            for &(i, ..) in &across {
                if strike {
                    out[i].strike = true;
                } else {
                    out[i].under = true;
                }
            }
        }
    }
    carry(seen, &mut out);
    out
}

/// Whether `stroke` is in the strikeout band (`strike`) or the underline band of a run on the
/// baseline `y` at `em`. Top-left quanta: above the baseline is a smaller `y`.
fn in_band(stroke: &Stroke, y: i64, em: i64, strike: bool) -> bool {
    if strike {
        y * 100 - STRIKE_HIGH * em <= stroke.y * 100 && stroke.y * 100 <= y * 100 - STRIKE_LOW * em
    } else {
        y <= stroke.y && stroke.y * 100 <= y * 100 + UNDER_DEPTH * em
    }
}

/// Whether a post ends at either end of each of `strokes`: a box's edge.
///
/// **Swept down the page** (review): the posts whose ends reach a stroke's `y` are held by their
/// `x`, so a stroke reads only the posts within [`END_TOLERANCE`] of its ends, where reading every
/// post for every stroke was quadratic in a page's lines.
fn boxed(strokes: &[Stroke], posts: &[Post]) -> Vec<bool> {
    let tops = |p: &Post| p.y0.saturating_sub(END_TOLERANCE);
    let bottoms = |p: &Post| p.y1.saturating_add(END_TOLERANCE);
    let mut starts: Vec<(i64, usize)> = posts.iter().map(tops).zip(0..).collect();
    let mut ends: Vec<(i64, usize)> = posts.iter().map(bottoms).zip(0..).collect();
    let mut order: Vec<(i64, usize)> = strokes.iter().map(|s| s.y).zip(0..).collect();
    starts.sort_unstable();
    ends.sort_unstable();
    order.sort_unstable();
    // How many posts reaching the stroke at hand sit at each `x`.
    let mut held = std::collections::BTreeMap::<i64, usize>::new();
    let (mut started, mut ended) = (0, 0);
    let mut out = vec![false; strokes.len()];
    for (y, k) in order {
        while let Some(&(_, p)) = starts.get(started).filter(|s| s.0 <= y) {
            *held.entry(posts[p].x).or_default() += 1;
            started += 1;
        }
        // A post ending above `y` started above it too, so it is held.
        while let Some(&(_, p)) = ends.get(ended).filter(|e| e.0 < y) {
            if let std::collections::btree_map::Entry::Occupied(mut at) = held.entry(posts[p].x) {
                *at.get_mut() -= 1;
                if *at.get() == 0 {
                    at.remove();
                }
            }
            ended += 1;
        }
        let near = |x: i64| {
            let reach = x.saturating_sub(END_TOLERANCE)..=x.saturating_add(END_TOLERANCE);
            held.range(reach).next().is_some()
        };
        out[k] = near(strokes[k].x0) || near(strokes[k].x1);
    }
    out
}

/// A space whose runs either side on its line carry a mark carries it too.
fn carry(seen: &[Seen], out: &mut [Marks]) {
    let placed = |k: usize| match seen.get(k) {
        Some(&Seen::Placed { y, em, .. }) => Some((y, em)),
        _ => None,
    };
    // Each stretch of spaces once, between the runs either side of it (review): a space at a time
    // searched its whole stretch again.
    let mut i = 0;
    while i < seen.len() {
        let start = i;
        while i < seen.len() && seen[i] == Seen::Space {
            i += 1;
        }
        if i == start {
            i += 1;
            continue;
        }
        let Some(b) = start.checked_sub(1) else {
            continue;
        };
        let (Some((yb, em)), Some((ya, _))) = (placed(b), placed(i)) else {
            continue;
        };
        if 10 * (ya - yb).abs() > em {
            continue;
        }
        let marks = Marks {
            strike: out[b].strike && out[i].strike,
            under: out[b].under && out[i].under,
        };
        out[start..i].fill(marks);
    }
}

/// Decision #154: mark the page's `runs` — in content order, `ems` beside them — struck through or
/// underlined where `ink` says.
pub(crate) fn assign(runs: &mut [TextRun], ems: &[Option<i64>], ink: &Ink) {
    if ink.strokes.is_empty() {
        return;
    }
    let seen: Vec<Seen> = runs
        .iter()
        .enumerate()
        .map(|(i, run)| {
            if run.text.trim().is_empty() {
                return Seen::Space;
            }
            match (run.geometry.measured(), ems.get(i).copied().flatten()) {
                (Some(b), Some(em)) if em > 0 && b.x1() > b.x0() => Seen::Placed {
                    x0: b.x0(),
                    x1: b.x1(),
                    y: run.locator.origin_y,
                    em,
                },
                _ => Seen::Unread,
            }
        })
        .collect();
    // A script is set off its line's baseline, so its line's underline can cross its own middle
    // (review): it is never struck, and the spaces beside it are carried again without it.
    let mut found = marks(&seen, ink);
    for (m, run) in found.iter_mut().zip(runs.iter()) {
        m.strike &= run.script.is_none();
    }
    carry(&seen, &mut found);
    for (run, m) in runs.iter_mut().zip(found) {
        run.strikeout = m.strike;
        run.underline = m.under;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A run `w` points wide at `x` points on the baseline `y` points, set at a 10-point em.
    fn at(x: i64, y: i64, w: i64) -> Seen {
        Seen::Placed {
            x0: x * 100,
            x1: (x + w) * 100,
            y: y * 100,
            em: 1000,
        }
    }

    /// A stroked line at `y` points from `x0` to `x1` points.
    fn line(y: f64, x0: i64, x1: i64) -> Stroke {
        Stroke {
            y: (y * 100.0) as i64,
            x0: x0 * 100,
            x1: x1 * 100,
            height: None,
        }
    }

    fn ink(strokes: &[Stroke], posts: &[Post]) -> Ink {
        Ink {
            strokes: strokes.to_vec(),
            posts: posts.to_vec(),
        }
    }

    const STRUCK: Marks = Marks {
        strike: true,
        under: false,
    };
    const UNDER: Marks = Marks {
        strike: false,
        under: true,
    };
    const NONE: Marks = Marks {
        strike: false,
        under: false,
    };

    /// **A line through a run's middle strikes it; one just under its baseline underlines it**:
    /// three runs on a 10-point line at y = 100, the first struck 3 points up, the third
    /// underlined 1.5 points down, the second marked by neither.
    #[test]
    fn a_line_through_a_run_strikes_it_and_one_under_underlines_it() {
        let seen = [at(50, 100, 40), at(95, 100, 40), at(140, 100, 40)];
        let got = marks(
            &seen,
            &ink(&[line(97.0, 50, 90), line(101.5, 140, 180)], &[]),
        );
        assert_eq!(got, [STRUCK, NONE, UNDER]);
    }

    /// **A space between two struck runs is struck too**, so the phrase is one span; one beside
    /// a struck run and an unmarked one is not.
    #[test]
    fn a_space_between_two_struck_runs_is_struck() {
        let seen = [
            at(50, 100, 40),
            Seen::Space,
            at(93, 100, 40),
            Seen::Space,
            at(140, 100, 40),
        ];
        let got = marks(&seen, &ink(&[line(97.0, 50, 133)], &[]));
        assert_eq!(got, [STRUCK, STRUCK, STRUCK, NONE, NONE]);
        // Two spaces between them, both.
        let seen = [at(50, 100, 40), Seen::Space, Seen::Space, at(93, 100, 40)];
        let got = marks(&seen, &ink(&[line(97.0, 50, 133)], &[]));
        assert_eq!(got, [STRUCK, STRUCK, STRUCK, STRUCK]);
        // Two struck runs on two lines: the space between them is on neither's line.
        let seen = [at(50, 100, 40), Seen::Space, at(50, 114, 40)];
        let got = marks(&seen, &ink(&[line(97.0, 50, 90), line(111.0, 50, 90)], &[]));
        assert_eq!(got, [STRUCK, NONE, STRUCK]);
    }

    /// **What is no mark**: a line over less than three quarters of the run; one reaching more
    /// than an em past the text it would mark, as a table's rule under a row does; the bottom of a
    /// box, a post at its end; a painted rectangle a highlight's height; a line above the strike
    /// band, and one below the underline band.
    #[test]
    fn lines_that_mark_nothing() {
        let run = [at(50, 100, 40)];
        let none = |strokes: &[Stroke], posts: &[Post]| marks(&run, &ink(strokes, posts));
        assert_eq!(
            none(&[line(97.0, 50, 75)], &[]),
            [NONE],
            "a third of the run"
        );
        assert_eq!(none(&[line(101.5, 20, 300)], &[]), [NONE], "a table's rule");
        let posts = [
            Post {
                x: 4800,
                y0: 9000,
                y1: 10200,
            },
            Post {
                x: 9200,
                y0: 9000,
                y1: 10200,
            },
        ];
        assert_eq!(
            none(&[line(101.5, 48, 92)], &posts),
            [NONE],
            "a box's bottom"
        );
        let highlight = Stroke {
            height: Some(1000),
            ..line(96.0, 50, 90)
        };
        assert_eq!(none(&[highlight], &[]), [NONE], "a highlight");
        assert_eq!(none(&[line(93.0, 50, 90)], &[]), [NONE], "above the band");
        assert_eq!(
            none(&[line(99.0, 50, 90)], &[]),
            [NONE],
            "under the strike band"
        );
        assert_eq!(none(&[line(104.0, 50, 90)], &[]), [NONE], "below the band");
        // The same lines, kept: a thin painted strike, and an underline just past the text.
        let thin = Stroke {
            height: Some(80),
            ..line(97.0, 50, 90)
        };
        assert_eq!(none(&[thin], &[]), [STRUCK]);
        assert_eq!(none(&[line(101.5, 45, 98)], &[]), [UNDER]);
    }

    /// **A rule under a whole line is no underline of the runs at its ends** (review): a running
    /// head's title at one end and its folio at the other, the rule between them under nothing;
    /// words a space apart along one underline are one underline.
    #[test]
    fn a_rule_whose_middle_marks_nothing_is_no_mark() {
        let seen = [at(72, 100, 60), at(500, 100, 40)];
        let got = marks(&seen, &ink(&[line(101.5, 72, 540)], &[]));
        assert_eq!(got, [NONE, NONE]);
        let words = [at(72, 100, 40), Seen::Space, at(115, 100, 40)];
        let got = marks(&words, &ink(&[line(101.5, 72, 155)], &[]));
        assert_eq!(got, [UNDER, UNDER, UNDER]);
    }

    /// **A line stroked thick is no mark** (review of ParseBench-2): a white letter on a square a
    /// stroked line 10 points wide paints is not struck through; the same line stroked thin is.
    #[test]
    fn a_line_stroked_thick_is_no_mark() {
        let rule = Rule {
            y: 9700,
            x0: 5000,
            x1: 9000,
        };
        let bar = QuantRect {
            x0: 5000,
            y0: 9200,
            x1: 9000,
            y1: 10200,
        };
        let run = [at(50, 100, 40)];
        let thick = Ink::of(&[rule], &[], &[], &[], &[bar]);
        assert_eq!(thick.strokes[0].height, Some(1000));
        assert_eq!(marks(&run, &thick), [NONE]);
        assert_eq!(marks(&run, &Ink::of(&[rule], &[], &[], &[], &[])), [STRUCK]);
    }

    /// The rules as they read every post for each stroke, every white rectangle for each
    /// rectangle, and every run within the page's biggest em of each stroke, before each was
    /// looked up instead.
    mod pairwise {
        use super::super::*;

        pub(super) fn boxed(stroke: &Stroke, posts: &[Post]) -> bool {
            posts.iter().any(|p| {
                ((p.x - stroke.x0).abs() <= END_TOLERANCE
                    || (p.x - stroke.x1).abs() <= END_TOLERANCE)
                    && p.y0 - END_TOLERANCE <= stroke.y
                    && stroke.y <= p.y1 + END_TOLERANCE
            })
        }

        pub(super) fn marks(seen: &[Seen], ink: &Ink) -> Vec<Marks> {
            let mut out = vec![Marks::default(); seen.len()];
            // The placed runs by baseline (review): a stroke reads those whose band the biggest
            // em can reach it from, where reading every run for every stroke was quadratic in a
            // page's lines.
            let mut by_y: Vec<(i64, usize)> = seen
                .iter()
                .enumerate()
                .filter_map(|(i, run)| match *run {
                    Seen::Placed { y, .. } => Some((y, i)),
                    _ => None,
                })
                .collect();
            by_y.sort_unstable();
            let big = seen
                .iter()
                .filter_map(|run| match *run {
                    Seen::Placed { em, .. } => Some(em),
                    _ => None,
                })
                .max()
                .unwrap_or(0);
            for stroke in ink.strokes.iter().filter(|s| !boxed(s, &ink.posts)) {
                let lo = by_y.partition_point(|&(y, _)| 100 * (stroke.y - y) > UNDER_DEPTH * big);
                let hi = by_y.partition_point(|&(y, _)| 100 * (y - stroke.y) <= STRIKE_HIGH * big);
                let near = &by_y[lo..hi];
                for strike in [true, false] {
                    // The runs it lies across, in the band it marks.
                    let across: Vec<(usize, i64, i64, i64)> = near
                        .iter()
                        .map(|&(_, i)| (i, &seen[i]))
                        .filter_map(|(i, run)| match *run {
                            Seen::Placed { x0, x1, y, em }
                                if in_band(stroke, y, em, strike)
                                    && stroke
                                        .height
                                        .is_none_or(|h| 100 * h <= MAX_THICKNESS * em)
                                    && 4 * (stroke.x1.min(x1) - stroke.x0.max(x0))
                                        >= 3 * (x1 - x0) =>
                            {
                                Some((i, x0, x1, em))
                            }
                            _ => None,
                        })
                        .collect();
                    let Some(em) = across.iter().map(|a| a.3).max() else {
                        continue;
                    };
                    // Under the text it marks along its length: no stretch of it longer than an
                    // em, at its ends or between two runs, marks no run.
                    let mut spans: Vec<(i64, i64)> = across.iter().map(|a| (a.1, a.2)).collect();
                    spans.sort_unstable();
                    let mut reach = stroke.x0;
                    let mut gap = false;
                    for (x0, x1) in spans {
                        gap |= x0 - reach > em;
                        reach = reach.max(x1);
                    }
                    if gap || stroke.x1 - reach > em {
                        continue;
                    }
                    for &(i, ..) in &across {
                        if strike {
                            out[i].strike = true;
                        } else {
                            out[i].under = true;
                        }
                    }
                }
            }
            carry(seen, &mut out);
            out
        }

        pub(super) fn white(rects: &[QuantRect], white: &[QuantRect]) -> Vec<QuantRect> {
            rects
                .iter()
                .filter(|r| !white.contains(r))
                .copied()
                .collect()
        }
    }

    /// **Looked up, a stroke is a box's edge, and a rectangle white, exactly where reading them
    /// all said so**: on a grid of half points, so ends land exactly a point from a post's `x`
    /// and its ends, over pages from a few lines to a thousand.
    #[test]
    fn the_lookups_read_every_page_as_pair_by_pair_did() {
        let mut seed = 0x2545_f491_4f6c_dd1d_u64;
        let mut next = |bound: i64| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % bound as u64) as i64 * 50
        };
        let (mut edges, mut strokes_read, mut whites) = (0, 0, 0);
        for round in 0..60 {
            let n = 1 + round * 17;
            let (span, across) = (2 + round as i64, 2 + 3 * n as i64);
            let posts: Vec<Post> = (0..n)
                .map(|_| {
                    let (y0, y1) = (next(span), next(span));
                    Post {
                        x: next(across),
                        y0: y0.min(y1),
                        y1: y0.max(y1),
                    }
                })
                .collect();
            let strokes: Vec<Stroke> = (0..n)
                .map(|_| {
                    let (x0, x1) = (next(across), next(across));
                    Stroke {
                        y: next(span),
                        x0: x0.min(x1),
                        x1: x0.max(x1),
                        height: None,
                    }
                })
                .collect();
            let swept = boxed(&strokes, &posts);
            for (stroke, got) in strokes.iter().zip(&swept) {
                assert_eq!(
                    *got,
                    pairwise::boxed(stroke, &posts),
                    "{stroke:?} {posts:?}"
                );
                edges += usize::from(*got);
                strokes_read += 1;
            }
            let mut rect = || {
                let (x0, y0) = (next(4), next(4));
                QuantRect {
                    x0,
                    y0,
                    x1: x0 + 50 + next(4),
                    y1: y0 + 50 + next(4),
                }
            };
            let rects: Vec<QuantRect> = (0..n).map(|_| rect()).collect();
            let white: Vec<QuantRect> = (0..n / 2).map(|_| rect()).collect();
            let kept = pairwise::white(&rects, &white);
            let (looked_up, read) = (
                Ink::of(&[], &[], &rects, &white, &[]),
                Ink::of(&[], &[], &kept, &[], &[]),
            );
            assert_eq!(looked_up.strokes, read.strokes);
            assert_eq!(looked_up.posts, read.posts);
            whites += rects.len() - kept.len();
        }
        assert!(
            edges > strokes_read / 10 && edges < strokes_read * 9 / 10,
            "{edges} of {strokes_read}"
        );
        assert!(whites > 0);
    }

    /// **A rule is as tall as the first bar drawn that holds it, looked up as read one by one**:
    /// rules and bars on a grid of half points, so edges meet, some rules drawn right to left, over
    /// pages from one bar to past a thousand, and as far out as an edge is quantized.
    #[test]
    fn a_rule_is_as_tall_as_the_first_bar_that_holds_it() {
        let mut seed = 0x9e37_79b9_7f4a_7c15_u64;
        let mut next = |bound: i64| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % bound as u64) as i64 * 50
        };
        let (mut bare, mut chosen, mut read) = (0, 0, 0);
        for round in 0..60 {
            let n = 1 + round * 20;
            // On a page of many bars most lie clear of a rule, so a few hold it, not hundreds.
            let (across, down) = (8 + round, 8 + 4 * round);
            let far = [
                0,
                ethos_parser_core::MAX_SAFE_INT - 50 * 400,
                -ethos_parser_core::MAX_SAFE_INT,
            ][round as usize % 3];
            let wide: Vec<QuantRect> = (0..n)
                .map(|_| {
                    let (x0, y0) = (far + next(across), far + next(down));
                    QuantRect {
                        x0,
                        y0,
                        x1: x0 + next(across),
                        y1: y0 + next(12),
                    }
                })
                .collect();
            let rules: Vec<Rule> = (0..n)
                .map(|_| Rule {
                    y: far + next(down),
                    x0: far + next(across),
                    x1: far + next(across),
                })
                .collect();
            let ink = Ink::of(&rules, &[], &[], &[], &wide);
            assert_eq!(ink.strokes.len(), rules.len());
            for (rule, stroke) in rules.iter().zip(&ink.strokes) {
                let (x0, x1) = (rule.x0.min(rule.x1), rule.x0.max(rule.x1));
                let mut holding = wide
                    .iter()
                    .filter(|b| b.y0 <= rule.y && rule.y <= b.y1 && b.x0 <= x0 && x1 <= b.x1)
                    .map(|b| b.y1 - b.y0);
                let first = holding.next();
                assert_eq!(stroke.height, first, "{rule:?} {wide:?}");
                bare += usize::from(first.is_none());
                chosen += usize::from(holding.any(|h| Some(h) != first));
                read += 1;
            }
        }
        assert!(
            bare > read / 10 && bare < read * 9 / 10 && chosen > read / 10,
            "{bare} bare and {chosen} of several heights, of {read}"
        );
    }

    /// **Swept down the page, each run is marked as reading every run near each stroke marked
    /// it**: runs, spaces and unread runs at ems from a point to a hundred, on baselines and ends a
    /// tenth of a point apart, under strokes thin and painted, some at a post's end.
    #[test]
    fn the_sweep_marks_every_page_as_the_window_did() {
        let mut seed = 0x9e37_79b9_7f4a_7c15_u64;
        let mut next = |bound: i64| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % bound as u64) as i64
        };
        let (mut struck, mut under, mut runs) = (0, 0, 0);
        for round in 0..80 {
            let n = 1 + round * 5;
            let seen: Vec<Seen> = (0..n)
                .map(|_| match next(10) {
                    0 => Seen::Space,
                    1 => Seen::Unread,
                    _ => {
                        let x0 = 10 * next(400);
                        Seen::Placed {
                            x0,
                            x1: x0 + 10 + 10 * next(300),
                            y: 10 * next(300),
                            em: [100, 400, 1000, 1000, 1000, 10_000][next(6) as usize],
                        }
                    }
                })
                .collect();
            let strokes: Vec<Stroke> = (0..n)
                .map(|_| {
                    // One in eight drawn right to left, which no ink gives but nothing forbids.
                    let (x0, x1) = (10 * next(500), 10 * next(500));
                    let (x0, x1) = if next(8) == 0 {
                        (x0, x1)
                    } else {
                        (x0.min(x1), x0.max(x1))
                    };
                    Stroke {
                        y: 10 * next(300),
                        x0,
                        x1,
                        height: [None, None, Some(10), Some(150)][next(4) as usize],
                    }
                })
                .collect();
            let posts: Vec<Post> = (0..n / 4)
                .map(|_| Post {
                    x: 10 * next(500),
                    y0: 10 * next(300),
                    y1: 10 * next(300) + 3000,
                })
                .collect();
            let ink = Ink { strokes, posts };
            let swept = marks(&seen, &ink);
            assert_eq!(swept, pairwise::marks(&seen, &ink), "{seen:?} {ink:?}");
            struck += swept.iter().filter(|m| m.strike).count();
            under += swept.iter().filter(|m| m.under).count();
            runs += seen.len();
        }
        assert!(
            struck > runs / 50 && under > runs / 50,
            "{struck} {under} of {runs}"
        );
    }
}
