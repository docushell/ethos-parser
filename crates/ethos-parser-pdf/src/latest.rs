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

//! **The newest of a sequence of points at most a given point in each of four coordinates** — the
//! question a rule asks when it reads every earlier box back to front for the first that contains,
//! or touches, a box: a box is the point `[x0, -x1, y0, -y1]`, and each of those two relations four
//! comparisons of such points.
//!
//! The points are held as trees of 1, 2, 4, ... points, the newest in the smallest: a point added
//! joins the trees below the first empty size into one of that size. Asked, the trees are read
//! newest first, and the first holding such a point gives it. A tree splits its points at their
//! median in each coordinate in turn, and each subtree keeps its least coordinates and its newest
//! point, so a subtree is passed where one of its least coordinates is above the one asked, or
//! where none of its points is newer than one found. A tree of `n` is built in time `n log n`, and
//! each point is built into at most `log n` of them.
//!
//! Points are built into the trees only when asked for: an ask reads the newest [`RECENT`] points
//! added since one by one first, and builds every point added since only where none of those
//! answers: a page of a few hundred boxes builds no tree, and reads them as it did before they were
//! indexed, and neither does one whose every box lies in the one it painted last.
//!
//! Asked instead for any such point of a kind — a box touching a box that a rule then reads more
//! closely — or for every one, the trees are read until one is found, or whole, a subtree passed
//! only where one of its least coordinates is above the one asked.

/// A sequence of points in four coordinates, asked for the newest, or any of a kind, at most a
/// given point.
#[derive(Debug)]
pub(crate) struct Latest {
    /// Tree `j` holds `2^j` points or none, the newer the smaller: every point but the `recent`.
    trees: Vec<Tree>,
    /// How many points the trees hold.
    built: usize,
    /// The points added since the trees were last built, oldest first.
    recent: Vec<[f64; 4]>,
    /// How many of them an ask reads one by one: [`RECENT`], and fewer in tests, so they reach
    /// the trees with few points.
    read: usize,
}

impl Default for Latest {
    fn default() -> Self {
        Self {
            trees: Vec::new(),
            built: 0,
            recent: Vec::new(),
            read: RECENT,
        }
    }
}

/// How many of the points added since the trees were built an ask reads one by one, before it
/// builds them into the trees.
const RECENT: usize = 512;

/// Points beside their place in the sequence, laid out so a subtree's root is the middle of its
/// range, its smaller-coordinate half before it and the rest after.
#[derive(Debug, Default)]
struct Tree {
    points: Vec<([f64; 4], usize)>,
    /// At each subtree's root, the least of each coordinate in it.
    least: Vec<[f64; 4]>,
    /// At each subtree's root, its newest point's place.
    newest: Vec<usize>,
}

impl Latest {
    /// Adds `point`, the newest.
    pub(crate) fn push(&mut self, point: [f64; 4]) {
        self.recent.push(point);
    }

    /// The place of the newest point each of whose coordinates is at most `bound`'s, as `<=` reads
    /// them: a coordinate that is not a number is at most nothing, and nothing is at most it.
    pub(crate) fn last_at_most(&mut self, bound: [f64; 4]) -> Option<usize> {
        let at_most = |p: &[f64; 4]| (0..4).all(|k| p[k] <= bound[k]);
        if let Some(back) = self.recent.iter().rev().take(self.read).position(at_most) {
            return Some(self.built + self.recent.len() - 1 - back);
        }
        if self.recent.len() > self.read {
            for point in std::mem::take(&mut self.recent) {
                self.build(point);
            }
        }
        self.trees.iter().find_map(|tree| {
            let mut found = None;
            tree.search(0, tree.points.len(), &bound, &mut found);
            found
        })
    }

    /// Whether `found` holds for the place of a point each of whose coordinates is at most
    /// `bound`'s: it is given such places, in no order, until it holds for one. The points added
    /// since the trees were built are read one by one where they are no more than an ask reads
    /// so, and built into the trees first where they are more.
    pub(crate) fn any_at_most(
        &mut self,
        bound: [f64; 4],
        mut found: impl FnMut(usize) -> bool,
    ) -> bool {
        if self.recent.len() > self.read {
            for point in std::mem::take(&mut self.recent) {
                self.build(point);
            }
        }
        (self.built..)
            .zip(&self.recent)
            .any(|(place, p)| (0..4).all(|k| p[k] <= bound[k]) && found(place))
            || self
                .trees
                .iter()
                .any(|tree| tree.any(0, tree.points.len(), &bound, &mut found))
    }

    /// Builds `point`, the next after those the trees hold, into them.
    fn build(&mut self, point: [f64; 4]) {
        let mut joined = vec![(point, self.built)];
        self.built += 1;
        for tree in &mut self.trees {
            if tree.points.is_empty() {
                *tree = Tree::of(joined);
                return;
            }
            joined.append(&mut std::mem::take(tree).points);
        }
        self.trees.push(Tree::of(joined));
    }
}

impl Tree {
    fn of(mut points: Vec<([f64; 4], usize)>) -> Self {
        split(&mut points, 0);
        let n = points.len();
        let mut tree = Tree {
            points,
            least: vec![[f64::INFINITY; 4]; n],
            newest: vec![0; n],
        };
        tree.summarize(0, n);
        tree
    }

    /// Fills in `least` and `newest` for the subtree over `lo..hi`, and gives them.
    fn summarize(&mut self, lo: usize, hi: usize) -> ([f64; 4], usize) {
        if lo >= hi {
            return ([f64::INFINITY; 4], 0);
        }
        let mid = lo + (hi - lo) / 2;
        let (before, before_newest) = self.summarize(lo, mid);
        let (after, after_newest) = self.summarize(mid + 1, hi);
        let (point, place) = self.points[mid];
        // `f64::min` passes over a coordinate that is not a number, which nothing is at most.
        let least = std::array::from_fn(|k| point[k].min(before[k]).min(after[k]));
        let newest = place.max(before_newest).max(after_newest);
        self.least[mid] = least;
        self.newest[mid] = newest;
        (least, newest)
    }

    /// The newest point over `lo..hi` at most `bound`, where it is newer than `found`.
    fn search(&self, lo: usize, hi: usize, bound: &[f64; 4], found: &mut Option<usize>) {
        if lo >= hi {
            return;
        }
        let mid = lo + (hi - lo) / 2;
        if found.is_some_and(|f| f >= self.newest[mid])
            || (0..4).any(|k| self.least[mid][k] > bound[k])
        {
            return;
        }
        let (point, place) = self.points[mid];
        if (0..4).all(|k| point[k] <= bound[k]) && found.is_none_or(|f| place > f) {
            *found = Some(place);
        }
        let newest = |lo: usize, hi: usize| (lo < hi).then(|| self.newest[lo + (hi - lo) / 2]);
        if newest(mid + 1, hi) >= newest(lo, mid) {
            self.search(mid + 1, hi, bound, found);
            self.search(lo, mid, bound, found);
        } else {
            self.search(lo, mid, bound, found);
            self.search(mid + 1, hi, bound, found);
        }
    }

    /// Whether `found` holds for a point over `lo..hi` at most `bound`.
    fn any<F: FnMut(usize) -> bool>(
        &self,
        lo: usize,
        hi: usize,
        bound: &[f64; 4],
        found: &mut F,
    ) -> bool {
        if lo >= hi {
            return false;
        }
        let mid = lo + (hi - lo) / 2;
        if (0..4).any(|k| self.least[mid][k] > bound[k]) {
            return false;
        }
        let (point, place) = self.points[mid];
        ((0..4).all(|k| point[k] <= bound[k]) && found(place))
            || self.any(lo, mid, bound, found)
            || self.any(mid + 1, hi, bound, found)
    }
}

/// Lays `points` out as a tree split on coordinate `depth % 4` at its root.
fn split(points: &mut [([f64; 4], usize)], depth: usize) {
    if points.len() < 2 {
        return;
    }
    let mid = points.len() / 2;
    let k = depth % 4;
    points.select_nth_unstable_by(mid, |a, b| a.0[k].total_cmp(&b.0[k]));
    let (before, after) = points.split_at_mut(mid);
    split(before, depth + 1);
    split(&mut after[1..], depth + 1);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **The oldest point added since the trees were built is read too**, however many were added:
    /// it alone at most the bound, behind as many points as an ask reads one by one, one fewer
    /// and one and two more; then a point added after, newest, answers.
    #[test]
    fn the_oldest_point_not_yet_built_is_read() {
        for len in [RECENT - 1, RECENT, RECENT + 1, RECENT + 2] {
            let mut latest = Latest::default();
            assert_eq!(latest.read, RECENT);
            latest.push([0.0; 4]);
            for _ in 1..len {
                latest.push([9.0; 4]);
            }
            assert_eq!(latest.last_at_most([1.0; 4]), Some(0), "{len}");
            latest.push([0.0; 4]);
            assert_eq!(latest.last_at_most([1.0; 4]), Some(len), "{len}");
            assert_eq!(latest.last_at_most([-1.0; 4]), None, "{len}");
        }
    }

    /// **The index gives what reading every point back to front gives**: points on a coarse grid,
    /// so coordinates tie, with infinities, signed zeros and coordinates that are not numbers among
    /// them, asked after some points added and not others, by asks reading none of the points
    /// added since the trees were built one by one, one, four and thirty-two.
    #[test]
    fn the_newest_point_at_most_a_bound_is_the_one_read_back_to_front() {
        let mut seed = 0x9e37_79b9_7f4a_7c15_u64;
        let mut next = |bound: u64| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed % bound
        };
        let value = |next: &mut dyn FnMut(u64) -> u64| match next(40) {
            0 => f64::NAN,
            1 => f64::INFINITY,
            2 => f64::NEG_INFINITY,
            3 => -0.0,
            4 => 0.0,
            v => (v as f64 - 20.0) / 4.0,
        };
        let (mut asked, mut found, mut many) = (0, 0, 0);
        for round in 0..40 {
            let mut latest = Latest {
                read: [0, 1, 4, 32][round % 4],
                ..Latest::default()
            };
            let mut points: Vec<[f64; 4]> = Vec::new();
            for _ in 0..(round * 7 + 1) {
                let point = std::array::from_fn(|_| value(&mut next));
                latest.push(point);
                points.push(point);
                // Some points asked after none, so the points added since the trees were built
                // pile up, and some after three.
                for _ in 0..[0, 0, 0, 1, 3][next(5) as usize] {
                    let bound: [f64; 4] = std::array::from_fn(|_| value(&mut next));
                    let at_most = |p: &[f64; 4]| (0..4).all(|k| p[k] <= bound[k]);
                    let read = points.iter().rposition(at_most);
                    // One ask in four is for every such point, which builds the points added
                    // since where the others do so only where none of those answers.
                    if next(4) == 0 {
                        let mut all = Vec::new();
                        latest.any_at_most(bound, |j| {
                            all.push(j);
                            false
                        });
                        all.sort_unstable();
                        let every: Vec<usize> =
                            (0..points.len()).filter(|&j| at_most(&points[j])).collect();
                        assert_eq!(all, every, "{bound:?} over {points:?}");
                        many += usize::from(every.len() > 1);
                        // And asked whether one is a given third of them, it stops at the first.
                        let third = next(3) as usize;
                        let mut given = 0;
                        let any = latest.any_at_most(bound, |j| {
                            given += 1;
                            j % 3 == third
                        });
                        let first = every.iter().filter(|&j| j % 3 != third).count() + 1;
                        assert_eq!(any, every.iter().any(|j| j % 3 == third));
                        assert!(given <= first.min(every.len()), "{given} of {every:?}");
                    } else {
                        assert_eq!(
                            latest.last_at_most(bound),
                            read,
                            "{bound:?} over {points:?}"
                        );
                    }
                    asked += 1;
                    found += usize::from(read.is_some());
                }
            }
        }
        assert!(
            found > asked / 10 && found < asked * 9 / 10 && many > asked / 40,
            "{found} and {many} of {asked}"
        );
    }
}
