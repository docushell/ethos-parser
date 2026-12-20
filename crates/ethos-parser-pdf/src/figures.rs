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

//! **Figure regions: paths a page paints, read as one drawing** — decision #46, under
//! `ethos_parser_core::FIGURE_RULE_V1` (`docs/34-FIGURE-REGIONS-SCOPE.md`).
//!
//! 1. **Every painted path's box**, on the page and in the forms it draws
//!    ([`crate::content::Interpreter::painted`]), less any whose box covers [`BACKGROUND`] of the
//!    page or more — that is the page's background — and any holding a line of prose, as clause 3
//!    reads one, or since decision #95 [`PANEL_CHARS`] characters of text however short its lines:
//!    a panel text is set on, which joins no drawing set on it beside the text.
//! 2. **Clustered by touch**: two boxes are one cluster where the gap between them is at most
//!    [`GAP`] across and at most [`GAP`] down.
//! 3. **Kept** where the cluster holds [`MIN_PATHS`] paths or more — or, since decision #95, fewer,
//!    one of them shaped, no text set inside the cluster and its sides within [`ICON_ASPECT`] of
//!    each other: an icon — covers between
//!    [`MIN_AREA_PER_TEN_THOUSAND`] ten-thousandths and [`BACKGROUND`] of the page, has less than
//!    half its area inside any one table found on the page, and holds no line of prose — no
//!    baseline inside it carrying more than [`MAX_LINE_CHARS`] characters other than whitespace.
//!
//! Its box is the union of its paths' boxes, within the page. **Where, never what**: a region
//! claims no run and names no caption; the runs inside it stay in the text and in reading order.
//! The constants were measured on ParseBench's visual-grounding pages
//! (`docs/34-FIGURE-REGIONS-SCOPE.md` §6).

use crate::tables::QuantRect;

/// Two painted paths are one cluster where the gap between their boxes is at most this across and
/// at most this down: 3 points, in centipoints.
pub const GAP: i64 = 300;

/// A cluster of fewer painted paths is a rule or a panel, not a figure — unless one of them draws
/// more than rectangles and axis-aligned lines, no text is set inside the cluster and it is compact
/// ([`ICON_ASPECT`]) — decision #95: an icon drawn in one path or two, which ground truth boxes one
/// by one.
pub const MIN_PATHS: usize = 3;

/// An icon is compact (decision #95): a cluster of fewer than [`MIN_PATHS`] paths is one only where
/// its longer side is at most this many times its shorter — a rule set in the margin, a bracket or
/// a connector drawn in one path is none.
pub const ICON_ASPECT: i64 = 4;

/// A path whose box holds this many characters of text, other than whitespace, is a panel text is
/// set on, however short its lines (decision #95): a narrow column's shaded background, whose lines
/// no [`MAX_LINE_CHARS`] reaches, set every drawing on it into one region with it.
pub const PANEL_CHARS: usize = 120;

/// A cluster covering less of the page than this many ten-thousandths is a speck: half a
/// thousandth, where a page's hairline rule drawn in pieces covers less and an icon set beside a
/// line of text more (`docs/34-FIGURE-REGIONS-SCOPE.md` §6.2).
pub const MIN_AREA_PER_TEN_THOUSAND: i128 = 5;

/// A path or a cluster covering this many tenths of the page or more is its background.
pub const BACKGROUND: i128 = 8;

/// The longest line a figure holds, in characters other than whitespace: a figure's labels are
/// short, and a shaded panel behind text is a text box.
pub const MAX_LINE_CHARS: usize = 60;

/// Baselines in one band this many centipoints tall read as one line for the prose clause.
const LINE_BAND: i64 = 150;

/// One figure region on a page, as the extract stage carries it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DetectedFigure {
    /// The union of its paths' boxes, within the page, in page space.
    pub rect: QuantRect,
}

/// The figure regions of one page, top to bottom and then left to right.
///
/// `painted` is every painted path's box in page space and whether the path is shaped — draws more
/// than rectangles and axis-aligned lines; `page` is the page's own box; `tables` are the tables
/// found on it; `runs` are its text runs, each its origin and its text.
pub(crate) fn detect(
    painted: &[(QuantRect, bool)],
    page: QuantRect,
    tables: &[QuantRect],
    runs: &[(i64, i64, &str)],
) -> Vec<DetectedFigure> {
    let area = |r: &QuantRect| i128::from(r.x1 - r.x0) * i128::from(r.y1 - r.y0);
    let page_area = area(&page);
    let sized: Vec<(QuantRect, bool)> = painted
        .iter()
        .copied()
        .filter(|(b, _)| area(b) * 10 < page_area * BACKGROUND)
        .collect();
    // Nothing painted but a background: no figure, so no text to look up.
    if sized.is_empty() {
        return Vec::new();
    }
    let text = Text::new(runs);
    let held = text.inside(sized.len(), &|i| sized[i].0);
    let prose = text.prose(sized.len(), &|i| sized[i].0);
    let (boxes, shaped): (Vec<QuantRect>, Vec<bool>) = sized
        .iter()
        .zip(held.iter().zip(&prose))
        .filter(|(_, (&held, &prose))| !prose && held < PANEL_CHARS)
        .map(|(&path, _)| path)
        .unzip();

    let mut parent = touching(&boxes);
    let mut clusters: std::collections::BTreeMap<usize, (QuantRect, usize, bool)> =
        std::collections::BTreeMap::new();
    for (i, b) in boxes.iter().enumerate() {
        let r = crate::tables::root(&mut parent, i);
        let c = clusters.entry(r).or_insert((*b, 0, false));
        c.0 = QuantRect {
            x0: c.0.x0.min(b.x0),
            y0: c.0.y0.min(b.y0),
            x1: c.0.x1.max(b.x1),
            y1: c.0.y1.max(b.y1),
        };
        c.1 += 1;
        c.2 |= shaped[i];
    }

    let clusters: Vec<(QuantRect, usize, bool)> = clusters.into_values().collect();
    let held = text.inside(clusters.len(), &|i| clusters[i].0);
    let kept: Vec<QuantRect> = clusters
        .iter()
        .zip(&held)
        .filter(|((b, paths, shaped), &held)| {
            let (w, h) = (b.x1 - b.x0, b.y1 - b.y0);
            *paths >= MIN_PATHS || (*shaped && held == 0 && ICON_ASPECT * w.min(h) >= w.max(h))
        })
        .filter_map(|((b, _, _), _)| {
            // Within the page: ink painted off it is not on it.
            let b = QuantRect {
                x0: b.x0.max(page.x0),
                y0: b.y0.max(page.y0),
                x1: b.x1.min(page.x1),
                y1: b.y1.min(page.y1),
            };
            (b.x0 < b.x1 && b.y0 < b.y1).then_some(b)
        })
        .filter(|b| {
            let a = area(b);
            a * 10_000 >= page_area * MIN_AREA_PER_TEN_THOUSAND && a * 10 < page_area * BACKGROUND
        })
        .filter(|b| {
            !tables.iter().any(|t| {
                let x = (b.x1.min(t.x1) - b.x0.max(t.x0)).max(0);
                let y = (b.y1.min(t.y1) - b.y0.max(t.y0)).max(0);
                2 * i128::from(x) * i128::from(y) >= area(b)
            })
        })
        .collect();
    let prose = text.prose(kept.len(), &|i| kept[i]);
    let mut out: Vec<DetectedFigure> = kept
        .into_iter()
        .zip(prose)
        .filter(|&(_, prose)| !prose)
        .map(|(rect, _)| DetectedFigure { rect })
        .collect();
    out.sort_by_key(|f| (f.rect.y0, f.rect.x0, f.rect.y1, f.rect.x1));
    out
}

/// The boxes' clusters by touch, as a union-find over the returned parents: two boxes touch where
/// the gap between them is at most [`GAP`] across and at most [`GAP`] down — where each box's
/// reach, the box widened by [`GAP`] to the right and below, meets the other's.
///
/// Swept in order of left edge, holding the boxes whose reach the sweep has not passed: every two
/// of them that touch are already one set, so a box joins each run of them it touches through one
/// member, never pair by pair. Time `n log n`, however the boxes overlap. Each box's edges are in
/// order (`x0 <= x1`, `y0 <= y1`), as [`crate::tables::quantize_rect`] makes them.
fn touching(boxes: &[QuantRect]) -> Vec<usize> {
    let n = boxes.len();
    let mut parent: Vec<usize> = (0..n).collect();
    let join = |parent: &mut Vec<usize>, a: usize, b: usize| {
        let (a, b) = (
            crate::tables::root(parent, a),
            crate::tables::root(parent, b),
        );
        parent[a] = b;
    };
    // The boxes in order of left edge, of how far right they reach, and of top edge, each beside
    // its index; and each box's rank in the last order.
    let order = |key: &dyn Fn(&QuantRect) -> i64| {
        let mut order: Vec<(i64, usize)> = boxes.iter().map(key).zip(0..).collect();
        order.sort_unstable();
        order
    };
    let (by_left, by_reach, by_top) = (order(&|b| b.x0), order(&|b| b.x1 + GAP), order(&|b| b.y0));
    let mut rank = vec![0; n];
    for (r, &(_, i)) in by_top.iter().enumerate() {
        rank[i] = r;
    }
    // Per rank, how far down a held box reaches and the rank; a tree of maxima over the ranks.
    let mut down = vec![(i64::MIN, 0); 2 * n];
    let set = |down: &mut Vec<(i64, usize)>, r: usize, v: (i64, usize)| {
        let mut i = r + n;
        down[i] = v;
        while i > 1 {
            i /= 2;
            down[i] = down[2 * i].max(down[2 * i + 1]);
        }
    };
    // The ranks held, and the first rank of each run of them known to be one set.
    let mut held: std::collections::BTreeSet<usize> = std::collections::BTreeSet::new();
    let mut starts: std::collections::BTreeSet<usize> = std::collections::BTreeSet::new();
    let mut passed = 0;
    for &(_, j) in &by_left {
        let b = boxes[j];
        while passed < n && by_reach[passed].0 < b.x0 {
            let r = rank[by_reach[passed].1];
            set(&mut down, r, (i64::MIN, 0));
            held.remove(&r);
            if starts.remove(&r) {
                if let Some(&next) = held.range(r + 1..).next() {
                    starts.insert(next);
                }
            }
            passed += 1;
        }
        // Held boxes whose top is at or above this one's and whose reach comes down to it: all
        // reach its top edge, so all touch one another and are one set.
        let above = by_top.partition_point(|&(y0, _)| y0 <= b.y0);
        let (mut lo, mut hi, mut deepest) = (n, above + n, (i64::MIN, 0));
        while lo < hi {
            if lo & 1 == 1 {
                deepest = deepest.max(down[lo]);
                lo += 1;
            }
            if hi & 1 == 1 {
                hi -= 1;
                deepest = deepest.max(down[hi]);
            }
            lo /= 2;
            hi /= 2;
        }
        if deepest.0 >= b.y0 {
            join(&mut parent, j, by_top[deepest.1].1);
        }
        // Held boxes whose top is below this one's and within its reach: one member of each run.
        let below = by_top
            .partition_point(|&(y0, _)| y0 <= b.y1 + GAP)
            .max(above);
        if let (Some(&first), Some(&last)) = (
            held.range(above..below).next(),
            held.range(above..below).next_back(),
        ) {
            let start = *starts
                .range(..=first)
                .next_back()
                .expect("the first rank held starts a run");
            join(&mut parent, j, by_top[start].1);
            let merged: Vec<usize> = starts.range(first + 1..last + 1).copied().collect();
            for s in merged {
                join(&mut parent, j, by_top[s].1);
                starts.remove(&s);
            }
        }
        let r = rank[j];
        held.insert(r);
        starts.insert(r);
        if let Some(&next) = held.range(r + 1..).next() {
            starts.insert(next);
        }
        set(&mut down, r, (b.y1 + GAP, r));
    }
    parent
}

/// The page's runs that carry a character other than whitespace, each its origin and that count,
/// in order of `x`: what [`detect`] asks of the text, asked of many boxes at once. Time
/// `(boxes + runs) log runs`, however many runs each box holds.
struct Text(Vec<(i64, i64, usize)>);

impl Text {
    fn new(runs: &[(i64, i64, &str)]) -> Self {
        let mut counted: Vec<(i64, i64, usize)> = runs
            .iter()
            .map(|&(x, y, text)| (x, y, text.chars().filter(|c| !c.is_whitespace()).count()))
            .filter(|&(_, _, chars)| chars > 0)
            .collect();
        counted.sort_unstable();
        Self(counted)
    }

    /// The characters of text, other than whitespace, set inside each of `n` boxes: the runs whose
    /// origin lies in it. Those left of the box's left edge, taken from those up to its right.
    fn inside(&self, n: usize, rect: &dyn Fn(usize) -> QuantRect) -> Vec<usize> {
        let mut sums = vec![0; n];
        if n == 0 || self.0.is_empty() {
            return sums;
        }
        let mut ys: Vec<i64> = self.0.iter().map(|&(_, y, _)| y).collect();
        ys.sort_unstable();
        ys.dedup();
        let rows: Vec<usize> = self
            .0
            .iter()
            .map(|&(_, y, _)| ys.partition_point(|&v| v < y) + 1)
            .collect();
        // A Fenwick tree over the rows: the characters on the first `i` of them.
        let below = |tree: &[usize], mut i: usize| {
            let mut s = 0;
            while i > 0 {
                s += tree[i];
                i &= i - 1;
            }
            s
        };
        for right in [false, true] {
            let mut order: Vec<(i64, usize)> = (0..n)
                .map(|q| (if right { rect(q).x1 } else { rect(q).x0 }, q))
                .collect();
            order.sort_unstable();
            let mut tree = vec![0; ys.len() + 1];
            let mut next = 0;
            for (_, q) in order {
                let r = rect(q);
                while next < self.0.len()
                    && (if right {
                        self.0[next].0 <= r.x1
                    } else {
                        self.0[next].0 < r.x0
                    })
                {
                    let mut i = rows[next];
                    while i < tree.len() {
                        tree[i] += self.0[next].2;
                        i += i & i.wrapping_neg();
                    }
                    next += 1;
                }
                let chars = below(&tree, ys.partition_point(|&v| v <= r.y1))
                    .saturating_sub(below(&tree, ys.partition_point(|&v| v < r.y0)));
                sums[q] = if right {
                    chars.saturating_sub(sums[q])
                } else {
                    chars
                };
            }
        }
        sums
    }

    /// Whether each of `n` boxes holds a line of prose: a band of baselines inside it carrying more
    /// than [`MAX_LINE_CHARS`] characters other than whitespace.
    fn prose(&self, n: usize, rect: &dyn Fn(usize) -> QuantRect) -> Vec<bool> {
        if n == 0 {
            return Vec::new();
        }
        let band = |y: i64| y.div_euclid(LINE_BAND);
        // The bands the box's top and bottom edges cut, each counted as a box of its own.
        let top = self.inside(n, &|q| {
            let r = rect(q);
            QuantRect {
                y1: r.y1.min((band(r.y0) + 1) * LINE_BAND - 1),
                ..r
            }
        });
        let bottom = self.inside(n, &|q| {
            let r = rect(q);
            QuantRect {
                y0: r.y0.max(band(r.y1) * LINE_BAND),
                ..r
            }
        });
        let mut prose: Vec<bool> = top
            .iter()
            .zip(&bottom)
            .map(|(&top, &bottom)| top > MAX_LINE_CHARS || bottom > MAX_LINE_CHARS)
            .collect();

        // The bands between lie whole inside the box, so only its sides decide: a band holds a line
        // of prose between them where one of its shortest stretches doing so lies between them.
        let mut cells: Vec<(i64, i64, usize)> = self
            .0
            .iter()
            .map(|&(x, y, chars)| (band(y), x, chars))
            .collect();
        cells.sort_unstable();
        // Each a stretch's left end, its band and its right end.
        let mut stretches: Vec<(i64, i64, i64)> = Vec::new();
        for line in cells.chunk_by(|a, b| a.0 == b.0) {
            let (mut end, mut chars) = (0, 0);
            for cell in line {
                while end < line.len() && chars <= MAX_LINE_CHARS {
                    chars += line[end].2;
                    end += 1;
                }
                if chars <= MAX_LINE_CHARS {
                    break;
                }
                stretches.push((cell.1, cell.0, line[end - 1].1));
                chars -= cell.2;
            }
        }
        let mut bands: Vec<i64> = stretches.iter().map(|&(_, t, _)| t).collect();
        bands.sort_unstable();
        bands.dedup();
        let m = bands.len();
        // Both taken from the right.
        stretches.sort_unstable();
        let mut order: Vec<(i64, usize)> = (0..n)
            .filter(|&q| band(rect(q).y1) - band(rect(q).y0) > 1)
            .map(|q| (rect(q).x0, q))
            .collect();
        order.sort_unstable();
        // Per band, the nearest right end of a stretch starting at the sweep or right of it; a tree
        // of minima over the bands.
        let mut nearest = vec![i64::MAX; 2 * m];
        for &(_, q) in order.iter().rev() {
            let r = rect(q);
            while let Some(&(start, t, end)) = stretches.last() {
                if start < r.x0 {
                    break;
                }
                stretches.pop();
                let mut i = bands.partition_point(|&b| b < t) + m;
                while i > 0 {
                    nearest[i] = nearest[i].min(end);
                    i /= 2;
                }
            }
            let mut lo = bands.partition_point(|&b| b <= band(r.y0)) + m;
            let mut hi = bands.partition_point(|&b| b < band(r.y1)) + m;
            while lo < hi {
                if lo & 1 == 1 {
                    prose[q] |= nearest[lo] <= r.x1;
                    lo += 1;
                }
                if hi & 1 == 1 {
                    hi -= 1;
                    prose[q] |= nearest[hi] <= r.x1;
                }
                lo /= 2;
                hi /= 2;
            }
        }
        prose
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// [`super::detect`] over paths that draw rectangles and lines alone, as every test before
    /// decision #95 drew them.
    fn detect(
        painted: &[QuantRect],
        page: QuantRect,
        tables: &[QuantRect],
        runs: &[(i64, i64, &str)],
    ) -> Vec<DetectedFigure> {
        let boxy: Vec<(QuantRect, bool)> = painted.iter().map(|&b| (b, false)).collect();
        super::detect(&boxy, page, tables, runs)
    }

    /// The rule as it read before clusters were swept by runs and text was asked of boxes at once:
    /// pair by pair, and run by run. What the tests compare the rule against.
    mod pairwise {
        use super::super::*;

        pub(super) fn detect(
            painted: &[(QuantRect, bool)],
            page: QuantRect,
            tables: &[QuantRect],
            runs: &[(i64, i64, &str)],
        ) -> Vec<DetectedFigure> {
            let area = |r: &QuantRect| i128::from(r.x1 - r.x0) * i128::from(r.y1 - r.y0);
            let page_area = area(&page);
            let (boxes, shaped): (Vec<QuantRect>, Vec<bool>) = painted
                .iter()
                .copied()
                .filter(|(b, _)| {
                    area(b) * 10 < page_area * BACKGROUND
                        && !holds_prose(b, runs)
                        && text_inside(b, runs) < PANEL_CHARS
                })
                .unzip();

            let mut parent = touching(&boxes);

            let mut clusters: std::collections::BTreeMap<usize, (QuantRect, usize, bool)> =
                std::collections::BTreeMap::new();
            for (i, b) in boxes.iter().enumerate() {
                let r = crate::tables::root(&mut parent, i);
                let c = clusters.entry(r).or_insert((*b, 0, false));
                c.0 = QuantRect {
                    x0: c.0.x0.min(b.x0),
                    y0: c.0.y0.min(b.y0),
                    x1: c.0.x1.max(b.x1),
                    y1: c.0.y1.max(b.y1),
                };
                c.1 += 1;
                c.2 |= shaped[i];
            }

            let mut out: Vec<DetectedFigure> = clusters
                .into_values()
                .filter(|(b, paths, shaped)| {
                    let (w, h) = (b.x1 - b.x0, b.y1 - b.y0);
                    *paths >= MIN_PATHS
                        || (*shaped
                            && text_inside(b, runs) == 0
                            && ICON_ASPECT * w.min(h) >= w.max(h))
                })
                .filter_map(|(b, _, _)| {
                    // Within the page: ink painted off it is not on it.
                    let b = QuantRect {
                        x0: b.x0.max(page.x0),
                        y0: b.y0.max(page.y0),
                        x1: b.x1.min(page.x1),
                        y1: b.y1.min(page.y1),
                    };
                    (b.x0 < b.x1 && b.y0 < b.y1).then_some(b)
                })
                .filter(|b| {
                    let a = area(b);
                    a * 10_000 >= page_area * MIN_AREA_PER_TEN_THOUSAND
                        && a * 10 < page_area * BACKGROUND
                })
                .filter(|b| {
                    !tables.iter().any(|t| {
                        let x = (b.x1.min(t.x1) - b.x0.max(t.x0)).max(0);
                        let y = (b.y1.min(t.y1) - b.y0.max(t.y0)).max(0);
                        2 * i128::from(x) * i128::from(y) >= area(b)
                    })
                })
                .filter(|b| !holds_prose(b, runs))
                .map(|rect| DetectedFigure { rect })
                .collect();
            out.sort_by_key(|f| (f.rect.y0, f.rect.x0, f.rect.y1, f.rect.x1));
            out
        }

        /// The characters of text, other than whitespace, set inside `b`: the runs whose origin lies in it.
        pub(super) fn text_inside(b: &QuantRect, runs: &[(i64, i64, &str)]) -> usize {
            runs.iter()
                .filter(|&&(x, y, _)| x >= b.x0 && x <= b.x1 && y >= b.y0 && y <= b.y1)
                .map(|(_, _, text)| text.chars().filter(|c| !c.is_whitespace()).count())
                .sum()
        }

        /// Whether `b` holds a line of prose: a band of baselines inside it carrying more than
        /// [`MAX_LINE_CHARS`] characters other than whitespace.
        pub(super) fn holds_prose(b: &QuantRect, runs: &[(i64, i64, &str)]) -> bool {
            let mut per_line: std::collections::BTreeMap<i64, usize> =
                std::collections::BTreeMap::new();
            for &(x, y, text) in runs {
                if x >= b.x0 && x <= b.x1 && y >= b.y0 && y <= b.y1 {
                    *per_line.entry(y.div_euclid(LINE_BAND)).or_insert(0) +=
                        text.chars().filter(|c| !c.is_whitespace()).count();
                }
            }
            per_line.values().any(|&chars| chars > MAX_LINE_CHARS)
        }

        pub(super) fn touching(boxes: &[QuantRect]) -> Vec<usize> {
            // Swept in order of left edge, so the inner loop stops at the first box too far right.
            let mut order: Vec<usize> = (0..boxes.len()).collect();
            order.sort_by_key(|&i| (boxes[i].x0, i));
            let mut parent: Vec<usize> = (0..boxes.len()).collect();
            for (k, &i) in order.iter().enumerate() {
                for &j in &order[k + 1..] {
                    if boxes[j].x0 - boxes[i].x1 > GAP {
                        break;
                    }
                    if boxes[j].y0 - boxes[i].y1 <= GAP && boxes[i].y0 - boxes[j].y1 <= GAP {
                        let (a, b) = (
                            crate::tables::root(&mut parent, i),
                            crate::tables::root(&mut parent, j),
                        );
                        parent[a] = b;
                    }
                }
            }

            parent
        }
    }

    /// The next number below `bound` from a xorshift over `seed`.
    fn next(seed: &mut u64, bound: i64) -> i64 {
        *seed ^= *seed << 13;
        *seed ^= *seed >> 7;
        *seed ^= *seed << 17;
        (*seed % bound.max(1) as u64) as i64
    }

    /// A box somewhere over a `span` square and a little past it, up to `reach` on a side; one in
    /// four sides is no length at all.
    fn somewhere(seed: &mut u64, span: i64, reach: i64) -> QuantRect {
        let (x, y) = (
            next(seed, span + span / 4) - span / 8,
            next(seed, span + span / 4) - span / 8,
        );
        let (w, h) = (
            next(seed, reach) * next(seed, 4).min(1),
            next(seed, reach) * next(seed, 4).min(1),
        );
        QuantRect {
            x0: x,
            y0: y,
            x1: x + w,
            y1: y + h,
        }
    }

    /// Each box's set, named by its first box.
    fn sets(mut parent: Vec<usize>) -> Vec<usize> {
        let mut first = vec![usize::MAX; parent.len()];
        (0..parent.len())
            .map(|i| {
                let r = crate::tables::root(&mut parent, i);
                first[r] = first[r].min(i);
                first[r]
            })
            .collect()
    }

    /// **Swept by runs and asked of every box at once, the rule reads each page as it did pair by
    /// pair**: the same sets of touching paths, the same text inside each box, the same lines of
    /// prose and the same figures — over random paths crowded so they touch and overlap every way,
    /// text set in bands of every fullness, sometimes on one shared column, and random tables.
    #[test]
    fn the_sweep_reads_every_page_as_pair_by_pair_did() {
        let mut seed = 0x9e37_79b9_7f4a_7c15_u64;
        let words: Vec<String> = (0..90)
            .map(|k| {
                if k % 9 == 0 {
                    " ".repeat(k / 9)
                } else {
                    format!(" {}", "x".repeat(k))
                }
            })
            .collect();
        // Two boxes of one set, joined by a box the sweep has passed, and a box set between them
        // touching neither: what comes after it and touches the lower joins their set, not it.
        let between: Vec<QuantRect> = [
            (0, 0, 5000, 10),
            (0, 1000, 5000, 1010),
            (0, 0, 100, 1010),
            (50, -100, 50, 1000),
            (1000, 500, 1000, 500),
            (1200, 850, 1200, 850),
        ]
        .iter()
        .map(|&(x0, y0, x1, y1)| QuantRect { x0, y0, x1, y1 })
        .collect();
        assert_eq!(sets(pairwise::touching(&between)), [0, 0, 0, 0, 4, 0]);
        assert_eq!(sets(touching(&between)), [0, 0, 0, 0, 4, 0]);
        let (mut joined, mut held, mut prose, mut figures) = (0, 0, 0, 0);
        for round in 0..600 {
            let s = &mut seed;
            let span = [3_000, 12_000, 80_000][round % 3];
            let painted: Vec<(QuantRect, bool)> = (0..next(s, 90))
                .map(|_| (somewhere(s, span, span / 6), next(s, 3) == 0))
                .collect();
            let runs: Vec<(i64, i64, &str)> = (0..next(s, 160))
                .map(|_| {
                    let x = if round % 2 == 0 {
                        next(s, 12) * (span / 12)
                    } else {
                        next(s, span)
                    };
                    (x, next(s, span), words[next(s, 90) as usize].as_str())
                })
                .collect();
            let boxes: Vec<QuantRect> = painted.iter().map(|&(b, _)| b).collect();
            let found = sets(touching(&boxes));
            assert_eq!(found, sets(pairwise::touching(&boxes)), "round {round}");
            joined += found.iter().enumerate().filter(|&(i, &f)| f != i).count();

            let mut asked = boxes.clone();
            asked.extend((0..20).map(|_| somewhere(s, span, span)));
            let text = Text::new(&runs);
            let inside = text.inside(asked.len(), &|i| asked[i]);
            let lines = text.prose(asked.len(), &|i| asked[i]);
            for (i, b) in asked.iter().enumerate() {
                assert_eq!(
                    inside[i],
                    pairwise::text_inside(b, &runs),
                    "round {round}, {b:?}"
                );
                assert_eq!(
                    lines[i],
                    pairwise::holds_prose(b, &runs),
                    "round {round}, {b:?}"
                );
            }
            held += inside.iter().filter(|&&chars| chars >= PANEL_CHARS).count();
            prose += lines.iter().filter(|&&line| line).count();

            let page = QuantRect {
                x0: 0,
                y0: 0,
                x1: span,
                y1: span,
            };
            let tables: Vec<QuantRect> = (0..next(s, 3))
                .map(|_| somewhere(s, span, span / 2))
                .collect();
            let out = super::detect(&painted, page, &tables, &runs);
            assert_eq!(
                out,
                pairwise::detect(&painted, page, &tables, &runs),
                "round {round}"
            );
            figures += out.len();
        }
        eprintln!("joined {joined}, held {held}, prose {prose}, figures {figures}");
    }

    /// **An icon of one path or two, set apart from text, is a figure** (decision #95): a shaped
    /// path alone, or beside a rectangle, is one; the same with a word set inside it, one drawing
    /// only rectangles, and one under half a thousandth of the page are none.
    #[test]
    fn an_icon_of_one_or_two_paths_set_apart_from_text_is_a_figure() {
        let icon = (pt(100, 100, 120, 120), true);
        assert_eq!(
            super::detect(&[icon], page(), &[], &[]),
            [DetectedFigure {
                rect: pt(100, 100, 120, 120)
            }]
        );
        let framed = [icon, (pt(98, 98, 122, 122), false)];
        assert_eq!(super::detect(&framed, page(), &[], &[]).len(), 1);
        let worded = super::detect(&[icon], page(), &[], &[(10500, 11000, "Go")]);
        assert!(worded.is_empty(), "a word set inside it: {worded:?}");
        let blank = super::detect(&[icon], page(), &[], &[(10500, 11000, " ")]);
        assert_eq!(blank.len(), 1, "whitespace is no text");
        let beside = super::detect(&[icon], page(), &[], &[(13000, 11000, "Go")]);
        assert_eq!(beside.len(), 1, "a word beside it, not inside");
        let boxes = [
            (pt(100, 100, 120, 120), false),
            (pt(121, 100, 140, 120), false),
        ];
        assert!(super::detect(&boxes, page(), &[], &[]).is_empty());
        let speck = (pt(100, 100, 110, 110), true);
        assert!(super::detect(&[speck], page(), &[], &[]).is_empty());
        let (compact, rule) = (
            (pt(100, 100, 180, 120), true),
            (pt(100, 100, 181, 120), true),
        );
        assert_eq!(
            super::detect(&[compact], page(), &[], &[]).len(),
            1,
            "four to one"
        );
        assert!(
            super::detect(&[rule], page(), &[], &[]).is_empty(),
            "longer than four to one: a rule or a connector"
        );
        let tall = (pt(100, 100, 120, 181), true);
        assert!(super::detect(&[tall], page(), &[], &[]).is_empty());
    }

    /// **A panel holding a column's text joins no drawing** (decision #95): two charts on one
    /// shaded panel are two figures where the panel holds 120 characters of text in lines too short
    /// to be prose, and one with the panel where it holds 119.
    #[test]
    fn a_panel_holding_a_column_of_text_joins_no_drawing() {
        let second: Vec<QuantRect> = chart()
            .iter()
            .map(|b| QuantRect {
                x0: b.x0 + 20000,
                x1: b.x1 + 20000,
                ..*b
            })
            .collect();
        let painted = [chart(), second, vec![pt(90, 90, 410, 300)]].concat();
        let lines = |chars: usize| -> Vec<String> {
            (0..4)
                .map(|i| "x".repeat(chars / 4 + usize::from(i < chars % 4)))
                .collect()
        };
        let found = |chars: usize| {
            let text = lines(chars);
            let runs: Vec<(i64, i64, &str)> = text
                .iter()
                .enumerate()
                .map(|(i, t)| (10000, 22000 + 1500 * i as i64, t.as_str()))
                .collect();
            detect(&painted, page(), &[], &runs)
        };
        assert_eq!(found(120).len(), 2, "{:?}", found(120));
        assert_eq!(
            found(119),
            [DetectedFigure {
                rect: pt(90, 90, 410, 300)
            }]
        );
    }

    /// A box from `x0, y0` to `x1, y1` points.
    fn pt(x0: i64, y0: i64, x1: i64, y1: i64) -> QuantRect {
        QuantRect {
            x0: x0 * 100,
            y0: y0 * 100,
            x1: x1 * 100,
            y1: y1 * 100,
        }
    }

    /// A US Letter page.
    fn page() -> QuantRect {
        pt(0, 0, 612, 792)
    }

    /// Three bars of a chart, 2 points apart, over a 100 x 60 point area.
    fn chart() -> Vec<QuantRect> {
        vec![
            pt(100, 100, 130, 160),
            pt(132, 120, 162, 160),
            pt(164, 140, 200, 160),
        ]
    }

    #[test]
    fn three_touching_paths_are_one_region_boxed_by_their_union() {
        assert_eq!(
            detect(&chart(), page(), &[], &[]),
            [DetectedFigure {
                rect: pt(100, 100, 200, 160)
            }]
        );
    }

    /// The gap is where it is stated: 3 points joins and 3.01 does not, across and down.
    #[test]
    fn three_points_apart_joins_and_more_does_not() {
        // The first box reaches the others only across its 3-point gap, and the third only down.
        let joined = vec![
            pt(100, 100, 130, 160),
            pt(133, 100, 160, 160),
            pt(133, 163, 160, 170),
        ];
        assert_eq!(detect(&joined, page(), &[], &[]).len(), 1);
        let apart = vec![
            pt(100, 100, 130, 160),
            QuantRect {
                x0: 13301,
                ..pt(0, 100, 160, 160)
            },
            pt(100, 163, 130, 170),
        ];
        let found = detect(&apart, page(), &[], &[]);
        assert!(
            found.is_empty(),
            "a cluster of two and one of one: {found:?}"
        );
        let down = vec![
            pt(100, 100, 130, 160),
            pt(100, 163, 130, 170),
            pt(100, 173, 130, 180),
        ];
        assert_eq!(detect(&down, page(), &[], &[]).len(), 1);
        let below = vec![
            pt(100, 100, 130, 160),
            pt(100, 163, 130, 170),
            QuantRect {
                y0: 17301,
                ..pt(100, 0, 130, 180)
            },
        ];
        assert!(detect(&below, page(), &[], &[]).is_empty());
    }

    #[test]
    fn two_paths_are_a_rule_or_a_panel_and_three_a_figure() {
        assert!(detect(&chart()[..2], page(), &[], &[]).is_empty());
        assert_eq!(detect(&chart(), page(), &[], &[]).len(), 1);
    }

    #[test]
    fn a_speck_is_not_a_figure_and_half_a_thousandth_of_the_page_is() {
        // 612 x 792 points: half a thousandth is 242.4 square points.
        let small = vec![
            pt(100, 100, 107, 110),
            pt(108, 100, 115, 110),
            pt(116, 100, 122, 110),
        ];
        assert!(
            detect(&small, page(), &[], &[]).is_empty(),
            "22 x 10 points is under half a thousandth"
        );
        let enough = vec![
            pt(100, 100, 108, 110),
            pt(109, 100, 117, 110),
            pt(118, 100, 125, 110),
        ];
        assert_eq!(
            detect(&enough, page(), &[], &[]).len(),
            1,
            "25 x 10 points is over it"
        );
    }

    /// A path covering most of the page is its background, and does not join what it holds; a
    /// cluster covering most of the page is not a figure either.
    #[test]
    fn the_page_background_is_neither_a_path_nor_a_figure() {
        let mut painted = chart();
        painted.push(pt(0, 0, 612, 792));
        assert_eq!(
            detect(&painted, page(), &[], &[]),
            [DetectedFigure {
                rect: pt(100, 100, 200, 160)
            }]
        );
        // 590 x 690 points: 84% of the page.
        let large = vec![
            pt(10, 10, 300, 700),
            pt(302, 10, 600, 400),
            pt(302, 402, 600, 700),
        ];
        assert!(detect(&large, page(), &[], &[]).is_empty());
    }

    #[test]
    fn a_cluster_half_inside_a_table_is_the_table_s() {
        let table = [pt(100, 100, 150, 160)];
        assert!(
            detect(&chart(), page(), &table, &[]).is_empty(),
            "exactly half inside"
        );
        let less = [pt(100, 100, 149, 160)];
        assert_eq!(
            detect(&chart(), page(), &less, &[]).len(),
            1,
            "less than half inside"
        );
    }

    /// **A panel holding prose joins no drawing**: two charts set on one shaded panel are two
    /// figures where the panel holds a line of prose beside them, and one with the panel where it
    /// holds only labels.
    #[test]
    fn a_panel_holding_prose_joins_no_drawing() {
        let second: Vec<QuantRect> = chart()
            .iter()
            .map(|b| QuantRect {
                x0: b.x0 + 20000,
                x1: b.x1 + 20000,
                ..*b
            })
            .collect();
        let painted = [chart(), second, vec![pt(90, 90, 410, 300)]].concat();
        let (prose, label) = ("x".repeat(61), "x".repeat(60));
        let found = |text: &str| detect(&painted, page(), &[], &[(10000, 25000, text)]);
        assert_eq!(
            found(&prose),
            [
                DetectedFigure {
                    rect: pt(100, 100, 200, 160)
                },
                DetectedFigure {
                    rect: pt(300, 100, 400, 160)
                }
            ]
        );
        assert_eq!(
            found(&label),
            [DetectedFigure {
                rect: pt(90, 90, 410, 300)
            }]
        );
    }

    /// A line of more than sixty characters inside the box is prose, and its box a text panel.
    #[test]
    fn a_line_of_prose_inside_makes_it_a_text_box() {
        let (thirty, thirty_one) = ("a".repeat(30), "a".repeat(31));
        let spaced = format!(" {thirty}   ");
        let long = "x".repeat(80);
        let (thirty, thirty_one, spaced, long) = (
            thirty.as_str(),
            thirty_one.as_str(),
            spaced.as_str(),
            long.as_str(),
        );
        let kept = |runs: &[(i64, i64, &str)]| detect(&chart(), page(), &[], runs).len();
        assert_eq!(
            kept(&[(10500, 13000, thirty), (14000, 13000, thirty)]),
            1,
            "sixty"
        );
        assert_eq!(
            kept(&[(10500, 13000, spaced), (14000, 13000, spaced)]),
            1,
            "spaces"
        );
        assert_eq!(
            kept(&[(10500, 13000, thirty), (14000, 13000, thirty_one)]),
            0,
            "sixty-one"
        );
        assert_eq!(
            kept(&[(10500, 13000, thirty_one), (14000, 13300, thirty_one)]),
            1,
            "two lines of thirty-one"
        );
        assert_eq!(kept(&[(10500, 17000, long)]), 1, "a line below the box");
    }

    #[test]
    fn a_region_is_cut_to_the_page_and_one_off_it_is_none() {
        let edge = vec![
            pt(580, 100, 640, 160),
            pt(560, 100, 578, 160),
            pt(540, 100, 558, 160),
        ];
        assert_eq!(
            detect(&edge, page(), &[], &[]),
            [DetectedFigure {
                rect: pt(540, 100, 612, 160)
            }]
        );
        let off = vec![
            pt(700, 100, 760, 160),
            pt(762, 100, 780, 160),
            pt(782, 100, 800, 160),
        ];
        assert!(detect(&off, page(), &[], &[]).is_empty());
    }

    /// A horizontal rule is a path with no height, and still a path: an axis drawn as three
    /// lines meeting at a corner is a cluster.
    #[test]
    fn lines_with_no_area_are_paths() {
        let axes = vec![
            pt(100, 100, 100, 200),
            pt(100, 200, 250, 200),
            pt(250, 100, 250, 200),
        ];
        assert_eq!(
            detect(&axes, page(), &[], &[]),
            [DetectedFigure {
                rect: pt(100, 100, 250, 200)
            }]
        );
    }

    #[test]
    fn regions_come_top_to_bottom_then_left_to_right() {
        let mut painted = chart();
        painted.extend(chart().iter().map(|r| QuantRect {
            y0: r.y0 + 30000,
            y1: r.y1 + 30000,
            ..*r
        }));
        painted.extend(chart().iter().map(|r| QuantRect {
            x0: r.x0 + 25000,
            x1: r.x1 + 25000,
            ..*r
        }));
        let found: Vec<(i64, i64)> = detect(&painted, page(), &[], &[])
            .iter()
            .map(|f| (f.rect.x0 / 100, f.rect.y0 / 100))
            .collect();
        assert_eq!(found, [(100, 100), (350, 100), (100, 400)]);
    }
}
