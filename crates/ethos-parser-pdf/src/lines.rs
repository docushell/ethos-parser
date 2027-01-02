//! A line chart's printed values, read back as its table — `point-labels-v1` (decision #66,
//! `docs/32-CHART-LABELS-SCOPE.md` §9).
//!
//! A line chart that prints a number at each of its points states a table, as a bar chart that
//! prints its numbers does (`crate::charts`), and this rule reads it the same way: a number is
//! paired with the one point it is set at, a point with the one label under it at the foot of the
//! plot, and a series with the legend swatch of its colour. A value is never read off a point's
//! height: a point that carries no number leaves its cell empty, and a line that prints none yields
//! no table. A line that prints a number at each end and nowhere else is read at its ends, its
//! categories the labels under them (decision #106). A line, a mark or a run the page clips away is
//! not read (decision #105).

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};

use ethos_parser_core::{EngineError, IdAllocator};

use crate::charts::{
    chart_table, hypot_floor, is_year, labels, number, title, Label, Value, SAME_EDGE,
};
use crate::tables::{DetectedTable, QuantRect};
use crate::text_state::Fill;
use crate::tracks::TrackRun;

/// A line the page stroked, its points in the top-left system, centipoints.
#[derive(Debug, Clone)]
pub(crate) struct Stroke {
    pub points: Vec<(i64, i64)>,
    pub colour: Fill,
}

/// A small mark the page filled — a point of a line, or a legend's swatch — top-left, centipoints.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Mark {
    pub rect: QuantRect,
    pub colour: Fill,
}

/// A point of a series: its centre, and the half-width of what marks it.
type Point = (i64, i64, i64);

/// A series that reads: its index, its rows — each a category label and a value label — and the
/// labels of the category row under it.
type Reading = (usize, Vec<(usize, usize)>, Vec<usize>);

/// The marks of one run: one colour, one width and one height, in half points.
type MarkKey = (Fill, i64, i64);

/// A number to seat (decision #89): its nearest distance, its label, and the points it reaches —
/// each a series and a point — nearest first.
type Candidate = (i64, usize, Vec<(usize, usize)>);

/// The number seated at each `(series, point)`, by its index among the candidates.
type Seats = std::collections::BTreeMap<(usize, usize), usize>;

/// One series: its points left to right — each a centre and the half-width of what marks it — and
/// its colour.
#[derive(Debug)]
struct Series {
    points: Vec<Point>,
    colour: Fill,
}

/// How far a point must stand right of the one before it, and how far one point of a line must
/// stand above or below another, for the line to be a series: half a point.
const STEP: i64 = 50;

/// Two points are one where they stand within a point and a half of each other each way: a line
/// drawn through its marks.
const SAME_POINT: i64 = 150;

/// A series keeps its numbers only where six points in ten carry one — or, since decision #106,
/// where its two numbers stand at its two ends.
const LABELLED_IN_TEN: usize = 6;

/// A number nearly as near another series' point is neither's: within one and a half times its
/// distance to its nearest, and a third of a point.
const AMBIGUOUS: (i64, i64, i64) = (3, 2, 30);

/// How many label lines below a plot its category row may stand.
const CATEGORY_LINES: usize = 40;

/// Past this many points on one page the rule reads nothing there: a map's or a drawing's lines,
/// never a chart that prints a number at each point.
const MAX_POINTS: usize = 200_000;

/// What comparing the lines on any page may cost (decision #215), as [`Kept`] counts it: a line is
/// compared with the lines near it, and a page may draw lines that are all near each other and no
/// two the same. Of 13,878 real files the page that needs most needs 2,467.
const MAX_COMPARED: usize = 1 << 22;

/// Every table `point-labels-v1` finds on one page, in the order of its series.
///
/// `bars` are the bars of every chart `bar-labels-v3` found on the page: a number set on a bar is
/// the bar's. `None` where comparing the page's lines costs [`MAX_COMPARED`] or more: which of them
/// are series is not known there, and a number may be any of theirs.
///
/// # Errors
///
/// An id the allocator cannot issue.
pub(crate) fn detect(
    page: u32,
    runs: &[TrackRun<'_>],
    strokes: &[Stroke],
    marks: &[Mark],
    bars: &[QuantRect],
    alloc: &mut IdAllocator,
) -> Result<Option<Vec<DetectedTable>>, EngineError> {
    let Some((series, swatches)) = series(strokes, marks) else {
        return Ok(None);
    };
    if series.is_empty() || series.iter().map(|s| s.points.len()).sum::<usize>() > MAX_POINTS {
        return Ok(Some(Vec::new()));
    }
    let labels = labels(runs);
    let free: Vec<usize> = (0..labels.len())
        .filter(|&k| !bars.iter().any(|b| covers(*b, &labels[k])))
        .collect();
    // A year names a time, as a category does, and is never a point's value: a timeline's dates
    // set at its marks, or a year axis set along a line, read so would be a table of dates.
    let numbers: Vec<usize> = free
        .iter()
        .copied()
        .filter(|&k| number(&labels[k].text).is_some() && !is_year(&labels[k].text))
        .collect();
    let cells = assign(&series, &labels, &numbers);

    // Each series that reads: its points' numbers, and the row of labels under them.
    let mut read: Vec<Reading> = Vec::new();
    for (si, s) in series.iter().enumerate() {
        let mine: Vec<(usize, usize)> = cells
            .iter()
            .filter(|&&(cs, _, _)| cs == si)
            .map(|&(_, p, k)| (p, k))
            .collect();
        let n = s.points.len();
        // Decision #106: a line that prints a number at each end and nowhere else keeps those two.
        let ends =
            mine.len() == 2 && mine.iter().any(|m| m.0 == 0) && mine.iter().any(|m| m.0 + 1 == n);
        if mine.len() < 2 || (10 * mine.len() < LABELLED_IN_TEN * n && !ends) {
            continue;
        }
        let values: Option<Vec<(usize, Value)>> = mine
            .iter()
            .map(|&(p, k)| number(&labels[k].text).map(|v| (p, v)))
            .collect();
        let Some(values) = values else { continue };
        // The numbers agree with the drawing in order: a point clearly higher on the page carries a
        // larger number.
        let agrees = values.iter().all(|&(p, v)| {
            let h = labels[mine.iter().find(|m| m.0 == p).map_or(0, |m| m.1)].h;
            values
                .iter()
                .all(|&(q, w)| !(2 * s.points[p].1 < 2 * s.points[q].1 - h && v <= w))
        });
        if !agrees {
            continue;
        }
        let pitch = pitch(&s.points);
        // Decision #89: below its own lowest point. Below the lowest point of every series set at
        // the same places, three charts stacked down a column read the bottom one's axis.
        let low = s.points.iter().map(|p| p.1 + p.2).max().unwrap_or(0);
        let taken: Vec<usize> = mine.iter().map(|m| m.1).collect();
        let pool: Vec<usize> = free
            .iter()
            .copied()
            .filter(|k| !taken.contains(k))
            .collect();
        let Some(categories) = categories(&s.points, &labels, &pool, pitch, low, ends) else {
            continue;
        };
        let rows: Vec<(usize, usize)> = mine
            .iter()
            .filter_map(|&(p, k)| categories[p].map(|c| (c, k)))
            .collect();
        let mut texts: Vec<&str> = rows.iter().map(|&(c, _)| labels[c].text.as_str()).collect();
        texts.sort_unstable();
        texts.dedup();
        if rows.len() < 2 || texts.len() != rows.len() {
            continue;
        }
        let row_of: Vec<usize> = categories.iter().flatten().copied().collect();
        read.push((si, rows, row_of));
    }

    // Series reading one row of categories are one table.
    let mut groups: Vec<(Vec<usize>, Vec<usize>)> = Vec::new();
    for (i, (_, _, row)) in read.iter().enumerate() {
        let mut key = row.clone();
        key.sort_unstable();
        match groups.iter_mut().find(|g| g.0 == key) {
            Some(g) => g.1.push(i),
            None => groups.push((key, vec![i])),
        }
    }
    let mut tables = Vec::new();
    for (_, members) in groups {
        let mut used: Vec<usize> = Vec::new();
        let mut categories: Vec<(i64, usize)> = Vec::new();
        for &m in &members {
            let (si, rows, _) = &read[m];
            for &(c, k) in rows {
                used.push(k);
                if !categories.iter().any(|&(_, o)| o == c) {
                    let x = series[*si]
                        .points
                        .iter()
                        .map(|p| p.0)
                        .min_by_key(|x| (labels[c].cx() - x).abs())
                        .unwrap_or(0);
                    categories.push((x, c));
                    used.push(c);
                }
            }
        }
        categories.sort_unstable();
        let points = members.iter().flat_map(|&m| &series[read[m].0].points);
        let plot = points.fold(None::<QuantRect>, |a, p| {
            let r = QuantRect {
                x0: p.0,
                y0: p.1,
                x1: p.0,
                y1: p.1,
            };
            Some(a.map_or(r, |a| QuantRect {
                x0: a.x0.min(r.x0),
                y0: a.y0.min(r.y0),
                x1: a.x1.max(r.x1),
                y1: a.y1.max(r.y1),
            }))
        });
        let Some(plot) = plot else { continue };
        let mut headers: Vec<Vec<usize>> = Vec::new();
        for &m in &members {
            let name = legend(series[read[m].0].colour, &labels, &swatches, plot, &used)
                .filter(|block| !headers.iter().any(|h| h.iter().any(|k| block.contains(k))))
                .unwrap_or_default();
            headers.push(name);
        }
        // A lone series with no legend takes the title over it, measured from its highest number as
        // a bar chart's is.
        if let [only] = &mut headers[..] {
            if only.is_empty() {
                let top = members
                    .iter()
                    .flat_map(|&m| read[m].1.iter().map(|r| labels[r.1].y0))
                    .fold(plot.y0, i64::min);
                only.extend(title(&labels, QuantRect { y0: top, ..plot }, &used));
            }
        }
        let rows: Vec<(Vec<usize>, Vec<Option<usize>>)> = categories
            .iter()
            .map(|&(_, c)| {
                let values = members
                    .iter()
                    .map(|&m| read[m].1.iter().find(|r| r.0 == c).map(|r| r.1))
                    .collect();
                (vec![c], values)
            })
            .collect();
        tables.push(chart_table(
            page,
            &headers,
            &rows,
            &[],
            &labels,
            runs,
            alloc,
            ethos_parser_core::TABLE_DETECTION_LINES_V1,
        )?);
    }
    Ok(Some(tables))
}

/// Whether a bar covers a fifth of a label: a number set on a bar is the bar's.
fn covers(bar: QuantRect, l: &Label) -> bool {
    let w = l.x1.min(bar.x1) - l.x0.max(bar.x0);
    let h = l.y1.min(bar.y1) - l.y0.max(bar.y0);
    let area = i128::from(l.x1 - l.x0) * i128::from(l.y1 - l.y0);
    w > 0 && h > 0 && 5 * i128::from(w) * i128::from(h) > area.max(1)
}

/// The median step between a series' points across the plot.
fn pitch(points: &[Point]) -> i64 {
    let mut steps: Vec<i64> = points.windows(2).map(|w| w[1].0 - w[0].0).collect();
    steps.sort_unstable();
    steps.get(steps.len() / 2).copied().unwrap_or(1).max(1)
}

/// The series on a page, and the swatches a legend may name them by.
///
/// A series is a stroked line of three points or more, each standing right of the one before it,
/// not all at one height, or three marks or more of one colour and one size, each standing right of
/// the one before. A line drawn over a series already read — through a run of marks, or the same
/// line drawn twice — is that series; a run of marks all on a longer line is the line. A swatch is any small mark, or a short level
/// stroke.
/// The lines a page stroked, a line stroked segment by segment joined into one (decision #89):
/// strokes of one colour, each turned to run left to right, the next starting where the last
/// ended and running on to its right. A producer may stroke a line one segment at a time, from
/// either end.
fn chained(strokes: &[Stroke]) -> Vec<Stroke> {
    let mut order: Vec<Stroke> = strokes
        .iter()
        .filter(|s| s.points.len() >= 2)
        .map(|s| {
            let mut s = s.clone();
            if s.points.windows(2).all(|w| w[1].0 < w[0].0) {
                s.points.reverse();
            }
            s
        })
        .collect();
    order.sort_by_key(|s| s.points[0]);
    let mut ends = Ends::of(&order);
    let mut out: Vec<Stroke> = Vec::new();
    for (k, s) in order.into_iter().enumerate() {
        let (start, end) = (s.points[0], s.points[s.points.len() - 1]);
        let joined = if s.points[1].0 > start.0 {
            ends.near(s.colour, start)
        } else {
            None
        };
        let line = match joined {
            Some(o) => {
                out[o].points.extend(&s.points[1..]);
                o
            }
            None => {
                out.push(s);
                out.len() - 1
            }
        };
        ends.reach(line, k, end.0);
    }
    out
}

/// Where the lines joined so far end, asked for the first of them to end where a stroke starts
/// ([`chained`]), the strokes asked from left to right. Every stroke ends a line at most once, so
/// the lines are held at their last strokes' ends, sorted by colour and height, under a tree
/// that gives the first line of any stretch of them: reading every line for every stroke was
/// quadratic in a page's strokes.
struct Ends {
    /// Every stroke's colour, the height it ends at, and its place from left to right, sorted.
    heights: Vec<(Fill, i64, usize)>,
    /// Each stroke's place in `heights`.
    places: Vec<usize>,
    /// The first line ending at each place of `heights`, [`NONE`] where none does, from
    /// `heights.len()` on; before them, at `i`, the first of the lines at `2 * i` and
    /// `2 * i + 1`.
    first: Vec<usize>,
    /// Where each line ends: how far right, and its last stroke's place in `heights`.
    lines: Vec<(i64, usize)>,
    /// The lines ending too far right of every stroke asked so far to be held, the leftmost first.
    ahead: BinaryHeap<Reverse<(i64, usize)>>,
}

/// No line, after every line.
const NONE: usize = usize::MAX;

impl Ends {
    /// The ends of `order`'s strokes, no line ending at any of them yet.
    fn of(order: &[Stroke]) -> Self {
        let mut heights: Vec<(Fill, i64, usize)> = order
            .iter()
            .zip(0..)
            .map(|(s, k)| (s.colour, s.points[s.points.len() - 1].1, k))
            .collect();
        heights.sort_unstable();
        let mut places = vec![0; order.len()];
        for (place, &(_, _, k)) in heights.iter().enumerate() {
            places[k] = place;
        }
        Ends {
            first: vec![NONE; 2 * heights.len()],
            heights,
            places,
            lines: Vec::new(),
            ahead: BinaryHeap::new(),
        }
    }

    /// The first line of `colour` ending within [`SAME_EDGE`] of `start` each way, where no
    /// stroke asked before started right of it.
    fn near(&mut self, colour: Fill, start: (i64, i64)) -> Option<usize> {
        while let Some(&Reverse((x, line))) = self.ahead.peek() {
            if x > start.0 + SAME_EDGE {
                break;
            }
            self.ahead.pop();
            self.hold(self.lines[line].1, line);
        }
        if !colour.same(colour) {
            return None; // a colour this reader does not know is no line's
        }
        let (top, foot) = (start.1 - SAME_EDGE, start.1 + SAME_EDGE);
        let lo = self.heights.partition_point(|h| (h.0, h.1) < (colour, top));
        let hi = self
            .heights
            .partition_point(|h| (h.0, h.1) <= (colour, foot));
        loop {
            let line = self.first_of(lo, hi);
            let &(x, place) = self.lines.get(line)?;
            if x >= start.0 - SAME_EDGE {
                return Some(line);
            }
            // Left of this stroke's start, so of every later one's: never read again.
            self.hold(place, NONE);
        }
    }

    /// `line` ends at stroke `k`'s end, `x` to the right, and no longer where it ended.
    fn reach(&mut self, line: usize, k: usize, x: i64) {
        let end = (x, self.places[k]);
        if line == self.lines.len() {
            self.lines.push(end);
        } else {
            let (_, before) = std::mem::replace(&mut self.lines[line], end);
            self.hold(before, NONE);
        }
        self.ahead.push(Reverse((x, line)));
    }

    /// Holds `line` at `place`.
    fn hold(&mut self, place: usize, line: usize) {
        let mut i = self.heights.len() + place;
        self.first[i] = line;
        while i > 1 {
            i /= 2;
            self.first[i] = self.first[2 * i].min(self.first[2 * i + 1]);
        }
    }

    /// The first line held from `lo` to before `hi`, or [`NONE`].
    fn first_of(&self, lo: usize, hi: usize) -> usize {
        let (mut lo, mut hi) = (lo + self.heights.len(), hi + self.heights.len());
        let mut first = NONE;
        while lo < hi {
            if lo % 2 == 1 {
                first = first.min(self.first[lo]);
                lo += 1;
            }
            if hi % 2 == 1 {
                hi -= 1;
                first = first.min(self.first[hi]);
            }
            lo /= 2;
            hi /= 2;
        }
        first
    }
}

fn series(strokes: &[Stroke], marks: &[Mark]) -> Option<(Vec<Series>, Vec<Mark>)> {
    let mut swatches: Vec<Mark> = marks.to_vec();
    let chained = chained(strokes);
    let mut lines: Vec<&Stroke> = Vec::new();
    for s in strokes {
        if let [a, b] = s.points[..] {
            let len = (b.0 - a.0).abs();
            if (a.1 - b.1).abs() < 30 && (300..=4000).contains(&len) {
                swatches.push(Mark {
                    rect: QuantRect {
                        x0: a.0.min(b.0),
                        y0: a.1 - 50,
                        x1: a.0.max(b.0),
                        y1: a.1 + 50,
                    },
                    colour: s.colour,
                });
            }
        }
    }
    for s in &chained {
        let rising = s.points.windows(2).all(|w| w[1].0 - w[0].0 > STEP);
        let level = s.points.windows(2).all(|w| (w[1].1 - w[0].1).abs() <= STEP);
        if s.points.len() >= 3 && rising && !level {
            lines.push(s);
        }
    }
    let mut runs: Vec<(MarkKey, Vec<Point>)> = Vec::new();
    for m in marks {
        let (w, h) = (m.rect.x1 - m.rect.x0, m.rect.y1 - m.rect.y0);
        let key = (m.colour, (w + 25).div_euclid(50), (h + 25).div_euclid(50));
        let point = (
            (m.rect.x0 + m.rect.x1).div_euclid(2),
            (m.rect.y0 + m.rect.y1).div_euclid(2),
            w.max(h).div_euclid(2),
        );
        match runs.iter_mut().find(|r| r.0 == key) {
            Some(r) => r.1.push(point),
            None => runs.push((key, vec![point])),
        }
    }
    let mut out: Vec<Series> = Vec::new();
    for (key, mut points) in runs {
        points.sort_unstable();
        points.dedup();
        if key.0.count != 0
            && points.len() >= 3
            && points.windows(2).all(|w| w[1].0 - w[0].0 > STEP)
        {
            out.push(Series {
                points,
                colour: key.0,
            });
        }
    }
    let lines = lines.into_iter().map(|line| Series {
        points: line.points.iter().map(|&(x, y)| (x, y, 0)).collect(),
        colour: line.colour,
    });
    Some((drawn_once(out, lines, MAX_COMPARED)?, swatches))
}

/// The series of `runs` and `lines`, without a line drawn over a series read before it, and
/// without a series of fewer points than a later line, all of them on that line; `None` where
/// comparing them costs `left` or more.
fn drawn_once(
    runs: Vec<Series>,
    lines: impl Iterator<Item = Series>,
    left: usize,
) -> Option<Vec<Series>> {
    let mut kept = Kept {
        left,
        ..Kept::default()
    };
    for run in runs {
        kept.push(run);
    }
    for line in lines {
        // Drawn over a series already read: its marks, or itself drawn twice.
        let over = kept.under(&line.points);
        if !over {
            kept.drop_on(&line.points);
        }
        if kept.left == 0 {
            return None;
        }
        if !over {
            kept.push(line);
        }
    }
    Some(kept.series.into_iter().flatten().collect())
}

/// Series by the cells, [`CELL`] on a side, their points stand in.
type Cells = HashMap<(i64, i64), Vec<usize>>;

/// The side of a cell: what stands within [`SAME_POINT`] of a point is in two cells each way.
const CELL: i64 = 2 * SAME_POINT;

/// The series read so far, looked up by where their points stand ([`drawn_once`]): comparing each
/// line with every one of them was quadratic in a page's lines.
#[derive(Default)]
struct Kept {
    /// Every series in the order read, `None` where a longer line took its place.
    series: Vec<Option<Series>>,
    /// The series of each point in each cell.
    through: Cells,
    /// Each series once, in the cell of its points that held the fewest when it was read.
    once: Cells,
    /// How many lines were asked about, and the last of them each series was compared with.
    asked: (usize, Vec<usize>),
    /// What comparing lines may still cost (decision #215): one is taken for each series looked at
    /// near a point, and one for each point looked for on another line. At none, nothing more is
    /// compared, and what [`Kept::under`] and [`Kept::drop_on`] find is not to be used.
    left: usize,
}

impl Kept {
    fn push(&mut self, s: Series) {
        let k = self.series.len();
        let held = |p: &&Point| self.once.get(&cell(**p)).map_or(0, Vec::len);
        if let Some(&p) = s.points.iter().min_by_key(held) {
            self.once.entry(cell(p)).or_default().push(k);
        }
        for &p in &s.points {
            self.through.entry(cell(p)).or_default().push(k);
        }
        self.series.push(Some(s));
        self.asked.1.push(0);
    }

    /// Whether eight in ten of a line's `points` stand on one series. At most a fifth of them are
    /// off such a series, so it is near one at least of any fifth and one more: only the series
    /// near the least crowded of them are compared.
    fn under(&mut self, points: &[Point]) -> bool {
        let off = points.len() / 5;
        let mut least: Vec<(usize, Point)> = points
            .iter()
            .map(|&p| (near(&self.through, p).map(Vec::len).sum(), p))
            .collect();
        least.select_nth_unstable(off);
        self.asked.0 += 1;
        for &(_, p) in &least[..=off] {
            for &k in near(&self.through, p).flatten() {
                self.left = self.left.saturating_sub(1);
                if self.left == 0 {
                    return false;
                }
                if std::mem::replace(&mut self.asked.1[k], self.asked.0) == self.asked.0 {
                    continue; // compared with this line already
                }
                let over = |s: &Series| stands(points, &s.points, off, &mut self.left);
                if self.series[k].as_ref().is_some_and(over) {
                    return true;
                }
            }
        }
        false
    }

    /// Drops every series of fewer points than a line's `points`, each of them on the line.
    fn drop_on(&mut self, points: &[Point]) {
        for &p in points {
            for &k in near(&self.once, p).flatten() {
                self.left = self.left.saturating_sub(1);
                if self.left == 0 {
                    return;
                }
                let on = |s: &Series| {
                    s.points.len() < points.len() && stands(&s.points, points, 0, &mut self.left)
                };
                if self.series[k].as_ref().is_some_and(on) {
                    self.series[k] = None;
                }
            }
        }
    }
}

/// The cell `p` stands in.
fn cell(p: Point) -> (i64, i64) {
    (p.0.div_euclid(CELL), p.1.div_euclid(CELL))
}

/// What the cells within [`SAME_POINT`] of `p` hold.
fn near(cells: &Cells, p: Point) -> impl Iterator<Item = &Vec<usize>> {
    let (x0, y0) = cell((p.0 - SAME_POINT, p.1 - SAME_POINT, 0));
    (x0..=x0 + 1).flat_map(move |x| (y0..=y0 + 1).filter_map(move |y| cells.get(&(x, y))))
}

/// Whether all but `off` of `a`'s points, or more, stand on one of `b`'s, both left to right; one
/// is taken from `left` for each of them looked for, and at none the walk ends, its answer not to be
/// used.
fn stands(a: &[Point], b: &[Point], off: usize, left: &mut usize) -> bool {
    let (mut from, mut bare) = (0, 0);
    a.iter().all(|p| {
        *left = left.saturating_sub(1);
        if *left == 0 {
            return false;
        }
        from += left_of(&b[from..], p.0 - SAME_POINT);
        let mut here = b[from..].iter().take_while(|q| q.0 <= p.0 + SAME_POINT);
        bare += usize::from(!here.any(|q| (p.1 - q.1).abs() <= SAME_POINT));
        bare <= off
    })
}

/// How many of `points`, left to right, stand left of `x`, looked for in steps that double: the
/// next point of a line is most often the next of another, and may be thousands on.
fn left_of(points: &[Point], x: i64) -> usize {
    let mut step = 1;
    while points.get(step - 1).is_some_and(|p| p.0 < x) {
        step *= 2;
    }
    let from = step / 2;
    from + points[from..points.len().min(step - 1)].partition_point(|p| p.0 < x)
}

/// How far label `l` stands from point `p` of a series `pitch` apart, in tenths of a centipoint, or
/// `None` where it is not set at the point: centred over or under it within a line and a half, or
/// beside it on its height within a line and a fifth.
fn reach(l: &Label, p: Point, pitch: i64) -> Option<i64> {
    let (x, y, r) = p;
    let dx = (l.cx() - x).abs();
    let half = (l.x1 - l.x0).div_euclid(2);
    if 10 * dx <= 10 * half + 3 * l.h && 20 * dx <= 9 * pitch {
        let over = y - r - l.y1;
        if l.cy() < y && 10 * over >= -3 * l.h && 2 * over <= 3 * l.h {
            return Some(10 * over.max(0) + dx);
        }
        let under = l.y0 - (y + r);
        if l.cy() > y && 10 * under >= -3 * l.h && 2 * under <= 3 * l.h {
            return Some(10 * under.max(0) + dx);
        }
    }
    if 10 * (l.cy() - y).abs() <= 6 * l.h {
        let right = l.x0 - (x + r);
        if right >= 0 && 10 * right <= 12 * l.h {
            return Some(10 * right);
        }
        let left = (x - r) - l.x1;
        if left >= 0 && 10 * left <= 12 * l.h {
            return Some(10 * left);
        }
    }
    None
}

/// Each number to the one point it is set at, over every series of the page, never one that
/// another series' point stands nearly as near. Decision #89: every number a chart prints is some
/// point's, so as many are seated as can be, each at the nearest point it can take — a series
/// that sets its numbers under its points, nearer the next line's points than its own, had them
/// taken by that line, and that line's own numbers left out. As `(series, point, label)`.
fn assign(series: &[Series], labels: &[Label], numbers: &[usize]) -> Vec<(usize, usize, usize)> {
    let pitches: Vec<i64> = series.iter().map(|s| pitch(&s.points)).collect();
    // Each number that reads: its nearest distance, and the points it reaches, nearest first.
    let mut options: Vec<Candidate> = Vec::new();
    for &k in numbers {
        let mut reached: Vec<(i64, usize, usize)> = Vec::new();
        for (si, s) in series.iter().enumerate() {
            for (pi, &p) in s.points.iter().enumerate() {
                if let Some(d) = reach(&labels[k], p, pitches[si]) {
                    reached.push((d, si, pi));
                }
            }
        }
        reached.sort_unstable();
        let Some(&(d, si, _)) = reached.first() else {
            continue;
        };
        let (num, den, slack) = AMBIGUOUS;
        if reached[1..]
            .iter()
            .any(|o| o.1 != si && den * o.0 <= num * d + den * 10 * slack)
        {
            continue;
        }
        options.push((d, k, reached.iter().map(|&(_, si, pi)| (si, pi)).collect()));
    }
    // A series' numbers are of one kind: where most of the numbers reaching its points end in a
    // percent sign, one that does not is none of its values, and the other way round — a bar's
    // `398`, set under a line of percentages' last point, stood nearer it than its own `4.6%`.
    let percent = |k: usize| labels[k].text.trim_end().ends_with('%');
    let mut kinds = vec![(0usize, 0usize); series.len()];
    for o in &options {
        for &(si, _) in &o.2 {
            if percent(o.1) {
                kinds[si].0 += 1;
            } else {
                kinds[si].1 += 1;
            }
        }
    }
    for o in &mut options {
        let with = percent(o.1);
        o.2.retain(|&(si, _)| {
            let (p, bare) = kinds[si];
            if with {
                p >= bare
            } else {
                bare >= p
            }
        });
    }
    options.sort_by_key(|o| (o.0, o.1));
    let mut seats = Seats::new();
    for i in 0..options.len() {
        seat(i, &options, &mut seats, &mut Vec::new());
    }
    seats
        .into_iter()
        .map(|((si, pi), i)| (si, pi, options[i].1))
        .collect()
}

/// Seats number `i` at the nearest point it reaches that is free, or whose number can be seated at
/// another point it reaches: whether it is seated.
fn seat(
    i: usize,
    options: &[Candidate],
    seats: &mut Seats,
    tried: &mut Vec<(usize, usize)>,
) -> bool {
    for &point in &options[i].2 {
        if tried.contains(&point) {
            continue;
        }
        tried.push(point);
        if seats
            .get(&point)
            .copied()
            .is_none_or(|j| seat(j, options, seats, tried))
        {
            seats.insert(point, i);
            return true;
        }
    }
    false
}

/// The labels naming a series' points: the first line of labels below its lowest point —
/// of the forty below it — holding one label under eight points in ten, no label twice and at most
/// half of them numbers but years. Indexed by point. Decision #89: a label reaching over a point
/// beside its own is set across several and names none of them — an axis's labels set close run
/// together — and its point is not counted against the line. Decision #106: for a line read at its
/// `ends`, a label under each end will do.
fn categories(
    points: &[Point],
    labels: &[Label],
    pool: &[usize],
    pitch: i64,
    low: i64,
    ends: bool,
) -> Option<Vec<Option<usize>>> {
    let mut below: Vec<usize> = pool
        .iter()
        .copied()
        .filter(|&k| labels[k].y0 >= low)
        .collect();
    below.sort_by_key(|&k| (labels[k].y0, labels[k].x0, k));
    let mut lines: Vec<Vec<usize>> = Vec::new();
    for k in below {
        match lines.last_mut() {
            Some(line) if 2 * (labels[k].y0 - labels[line[0]].y0) <= labels[k].h => line.push(k),
            _ => lines.push(vec![k]),
        }
    }
    for line in lines.iter().take(CATEGORY_LINES) {
        let across = |i: usize, k: usize| {
            i.checked_sub(1)
                .is_some_and(|j| labels[k].x0 <= points[j].0)
                || points.get(i + 1).is_some_and(|n| labels[k].x1 >= n.0)
        };
        let mut spanned = 0;
        let got: Vec<Option<usize>> = points
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let under: Vec<usize> = line
                    .iter()
                    .copied()
                    .filter(|&k| 5 * (labels[k].cx() - p.0).abs() <= 2 * pitch)
                    .collect();
                match under[..] {
                    [k] if across(i, k) => {
                        spanned += 1;
                        None
                    }
                    [k] => Some(k),
                    _ => None,
                }
            })
            .collect();
        let found: Vec<usize> = got.iter().flatten().copied().collect();
        let mut distinct = found.clone();
        distinct.sort_unstable();
        distinct.dedup();
        let numeric = found
            .iter()
            .filter(|&&k| number(&labels[k].text).is_some() && !is_year(&labels[k].text))
            .count();
        let at_ends = ends && got[0].is_some() && got[points.len() - 1].is_some();
        if (10 * found.len() >= 8 * (points.len() - spanned) || at_ends)
            && 2 * numeric <= found.len()
            && distinct.len() == found.len()
        {
            return Some(got);
        }
    }
    None
}

/// A series' name: beside the nearest swatch of its colour, the block of lines starting just right
/// of it — the line that starts there and the lines of its left edge above and below it, each read
/// up to the next swatch on its row — unless another name stands almost as near.
pub(crate) fn legend(
    colour: Fill,
    labels: &[Label],
    swatches: &[Mark],
    plot: QuantRect,
    used: &[usize],
) -> Option<Vec<usize>> {
    if colour.count == 0 {
        return None;
    }
    let mut found: Vec<(i64, Vec<usize>, String)> = Vec::new();
    for s in swatches.iter().filter(|s| s.colour == colour) {
        let cy = (s.rect.y0 + s.rect.y1).div_euclid(2);
        let first: Vec<usize> = (0..labels.len())
            .filter(|&k| {
                let l = &labels[k];
                !used.contains(&k)
                    && l.x0 >= s.rect.x1
                    && l.x0 - s.rect.x1 <= 2 * l.h
                    && 5 * (l.cy() - cy).abs() <= 8 * l.h
            })
            .collect();
        // Decision #90: the one nearest the swatch's line, a legend set in rows naming each row's
        // swatch by its own line.
        let Some(&lead) = first
            .iter()
            .min_by_key(|&&k| ((labels[k].cy() - cy).abs(), labels[k].x0, k))
        else {
            continue;
        };
        let x0 = labels[lead].x0;
        let stop = swatches
            .iter()
            .filter(|o| {
                o.rect.x0 > s.rect.x1
                    && ((o.rect.y0 + o.rect.y1).div_euclid(2) - cy).abs() <= 2 * labels[lead].h
            })
            .map(|o| o.rect.x0)
            .min()
            .unwrap_or(i64::MAX);
        // Decision #90: a line led by a swatch of its own is the next entry's name — a legend set
        // in rows — where that swatch is not this entry's, set between its two lines.
        let mut starts: Vec<usize> = (0..labels.len())
            .filter(|&k| {
                let l = &labels[k];
                2 * (l.x0 - x0).abs() <= l.h
                    && 5 * (l.cy() - cy).abs() <= 11 * l.h
                    && (k == lead
                        || !swatches.iter().any(|o| {
                            o.rect != s.rect
                                && o.rect.x1 <= l.x0
                                && l.x0 - o.rect.x1 <= 2 * l.h
                                && 5 * ((o.rect.y0 + o.rect.y1).div_euclid(2) - l.cy()).abs()
                                    <= 3 * l.h
                        }))
            })
            .collect();
        starts.sort_by_key(|&k| (labels[k].y0, k));
        let mut block: Vec<usize> = Vec::new();
        let mut lines: Vec<String> = Vec::new();
        for k in starts {
            let l = &labels[k];
            let mut row: Vec<usize> = (0..labels.len())
                .filter(|&o| {
                    let m = &labels[o];
                    !used.contains(&o)
                        && 10 * (m.base - l.base).abs() <= 3 * l.h
                        && 2 * m.x0 >= 2 * x0 - l.h
                        && m.x1 <= stop
                })
                .collect();
            row.sort_by_key(|&o| (labels[o].x0, o));
            let text = row
                .iter()
                .map(|&o| labels[o].text.as_str())
                .collect::<Vec<_>>()
                .join(" ");
            if !text.is_empty() && !lines.contains(&text) {
                lines.push(text);
                for o in row {
                    if !block.contains(&o) {
                        block.push(o);
                    }
                }
            }
        }
        let text = lines.join(" ");
        if block.is_empty() || (number(&text).is_some() && !is_year(&text)) {
            continue;
        }
        let (sx, sy) = ((s.rect.x0 + s.rect.x1).div_euclid(2), cy);
        let dx = (plot.x0 - sx).max(0).max(sx - plot.x1);
        let dy = (plot.y0 - sy).max(0).max(sy - plot.y1);
        let d = hypot_floor(dx, dy);
        if d > (plot.x1 - plot.x0).max(plot.y1 - plot.y0) {
            continue;
        }
        found.push((d, block, text));
    }
    found.sort_by(|a, b| (a.0, &a.2).cmp(&(b.0, &b.2)));
    let (d, block, name) = found.first()?;
    if found
        .iter()
        .any(|(od, _, other)| other != name && *od < 2 * d + 500)
    {
        return None;
    }
    Some(block.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ethos_parser_core::Profile;

    fn alloc() -> IdAllocator {
        IdAllocator::new(Profile::default().profile_sha256().expect("hashes"))
    }

    /// What the rule reads on a page whose lines it may compare.
    fn detect(
        page: u32,
        runs: &[TrackRun<'_>],
        strokes: &[Stroke],
        marks: &[Mark],
        bars: &[QuantRect],
        alloc: &mut IdAllocator,
    ) -> Result<Vec<DetectedTable>, EngineError> {
        super::detect(page, runs, strokes, marks, bars, alloc).map(|read| read.expect("compared"))
    }

    /// A 10pt label at `(x, y)` points — `y` its baseline — `w` points wide.
    fn run(x: i64, y: i64, w: i64, text: &'static str) -> TrackRun<'static> {
        let (x, y, w) = (x * 100, y * 100, w * 100);
        TrackRun {
            x,
            y,
            em: Some(1000),
            rect: Some(QuantRect {
                x0: x,
                y0: y - 800,
                x1: x + w,
                y1: y + 200,
            }),
            text,
            claimed: false,
        }
    }

    fn rgb(r: i32, g: i32, b: i32) -> Fill {
        Fill {
            components: [r, g, b, 0],
            count: 3,
        }
    }

    /// A line through `(x, y)` points.
    fn line(points: &[(i64, i64)], colour: Fill) -> Stroke {
        Stroke {
            points: points.iter().map(|&(x, y)| (x * 100, y * 100)).collect(),
            colour,
        }
    }

    /// Text of the cell at `(row, column)`.
    fn cell(t: &DetectedTable, row: u32, column: u32) -> Option<String> {
        t.cells
            .iter()
            .find(|c| c.position.row == row && c.position.column == column)
            .map(|c| c.text.clone())
    }

    /// One line of five points rising left to right, a number over each, a year under each, and
    /// a title over the chart.
    fn one_line() -> (Vec<TrackRun<'static>>, Vec<Stroke>) {
        let points = [(100, 300), (150, 280), (200, 260), (250, 240), (300, 220)];
        let mut runs = vec![run(160, 195, 80, "Wages growth")];
        for (i, &(x, y)) in points.iter().enumerate() {
            runs.push(run(
                x - 8,
                y - 4,
                16,
                ["4.1", "4.5", "4.9", "5.3", "5.7"][i],
            ));
            runs.push(run(
                x - 10,
                340,
                20,
                ["2020", "2021", "2022", "2023", "2024"][i],
            ));
        }
        (runs, vec![line(&points, rgb(0, 0, 900))])
    }

    /// **A line printing a number at each point is a table**: a row per category under the plot,
    /// its numbers in one column named by the title over the chart.
    #[test]
    fn a_line_printing_its_numbers_is_a_table() {
        let (runs, strokes) = one_line();
        let t = detect(1, &runs, &strokes, &[], &[], &mut alloc()).expect("reads");
        assert_eq!(t.len(), 1);
        let t = &t[0];
        assert_eq!(t.rule, ethos_parser_core::TABLE_DETECTION_LINES_V1);
        assert_eq!((t.rows, t.columns), (6, 2));
        assert_eq!(cell(t, 0, 1).as_deref(), Some("Wages growth"));
        assert_eq!(cell(t, 1, 0).as_deref(), Some("2020"));
        assert_eq!(cell(t, 1, 1).as_deref(), Some("4.1"));
        assert_eq!(cell(t, 5, 1).as_deref(), Some("5.7"));
    }

    /// **The numbers must agree with the drawing**: a point higher on the page never carries a
    /// smaller number, and six points in ten must carry one.
    #[test]
    fn numbers_that_disagree_with_the_drawing_or_leave_most_points_bare_are_no_table() {
        let (mut runs, strokes) = one_line();
        // The highest point's number made the smallest.
        let k = runs.iter().position(|r| r.text == "5.7").expect("there");
        runs[k].text = "1.0";
        assert!(detect(1, &runs, &strokes, &[], &[], &mut alloc())
            .expect("reads")
            .is_empty());
        // Three of five points bare, the last among them.
        let (runs, strokes) = one_line();
        let runs: Vec<TrackRun<'static>> = runs
            .into_iter()
            .filter(|r| !["4.9", "5.3", "5.7"].contains(&r.text))
            .collect();
        assert!(detect(1, &runs, &strokes, &[], &[], &mut alloc())
            .expect("reads")
            .is_empty());
    }

    /// **A line that prints a number at each end and nowhere else is read at its ends** (decision
    /// #106): a row for its first category and one for its last. Its category row may name its
    /// ends alone; a row naming one end and a middle point names none, and a row over the axis
    /// naming only one end is passed over for the axis. A third number, or a number
    /// at one end and a middle point, keeps the six in ten asked of a line; and a higher end still
    /// never carries the smaller number.
    #[test]
    fn a_line_numbered_at_its_ends_is_read_at_its_ends() {
        // Seven points rising left to right, numbers over those in `numbered`, years under those in
        // `named`, a title over the chart.
        let read = |numbered: &[usize], named: &[usize], last: &'static str, note: Option<i64>| {
            let values = ["4.1", "4.3", "4.5", "4.7", "4.9", "5.1", last];
            let years = ["2018", "2019", "2020", "2021", "2022", "2023", "2024"];
            let points: Vec<(i64, i64)> = (0..7).map(|i| (100 + 50 * i, 300 - 10 * i)).collect();
            let mut runs = vec![run(220, 195, 80, "Wages growth")];
            if let Some(i) = note {
                runs.push(run(90 + 50 * i, 320, 20, "Note"));
            }
            for (i, &(x, y)) in points.iter().enumerate() {
                if numbered.contains(&i) {
                    runs.push(run(x - 8, y - 4, 16, values[i]));
                }
                if named.contains(&i) {
                    runs.push(run(x - 10, 340, 20, years[i]));
                }
            }
            let strokes = vec![line(&points, rgb(0, 0, 900))];
            detect(1, &runs, &strokes, &[], &[], &mut alloc()).expect("reads")
        };
        let all = [0, 1, 2, 3, 4, 5, 6];
        let t = read(&[0, 6], &all, "5.3", None);
        assert_eq!(t.len(), 1, "{t:?}");
        assert_eq!((t[0].rows, t[0].columns), (3, 2));
        assert_eq!(cell(&t[0], 0, 1).as_deref(), Some("Wages growth"));
        assert_eq!(cell(&t[0], 1, 0).as_deref(), Some("2018"));
        assert_eq!(cell(&t[0], 1, 1).as_deref(), Some("4.1"));
        assert_eq!(cell(&t[0], 2, 0).as_deref(), Some("2024"));
        assert_eq!(cell(&t[0], 2, 1).as_deref(), Some("5.3"));
        let t = read(&[0, 6], &[0, 6], "5.3", None);
        assert_eq!(t.len(), 1, "{t:?}");
        assert_eq!(cell(&t[0], 2, 0).as_deref(), Some("2024"));
        assert!(read(&[0, 6], &[0, 3], "5.3", None).is_empty());
        assert!(read(&[0, 6], &[3, 6], "5.3", None).is_empty());
        assert!(read(&[0, 3, 6], &all, "5.3", None).is_empty());
        assert!(read(&[0, 3], &all, "5.3", None).is_empty());
        assert!(read(&[3, 6], &all, "5.3", None).is_empty());
        assert!(read(&[0, 6], &all, "3.0", None).is_empty());
        for end in [0, 6] {
            let t = read(&[0, 6], &[0, 6], "5.3", Some(end));
            assert_eq!(t.len(), 1, "{t:?}");
            assert_eq!(cell(&t[0], 1, 0).as_deref(), Some("2018"));
            assert_eq!(cell(&t[0], 2, 0).as_deref(), Some("2024"));
        }
    }

    /// **Two lines sharing one row of categories are one table**, each named by the label beside a
    /// legend stroke of its colour; a number standing nearly as near the other line's point is
    /// neither's.
    #[test]
    fn two_lines_with_a_legend_are_one_table() {
        let (blue, red) = (rgb(0, 0, 900), rgb(900, 0, 0));
        let upper = [(100, 200), (150, 195), (200, 190), (250, 185), (300, 180)];
        let lower = [(100, 300), (150, 290), (200, 280), (250, 270), (300, 260)];
        let mut runs = Vec::new();
        for i in 0..5 {
            let (x, y) = upper[i];
            runs.push(run(
                x - 8,
                y - 4,
                16,
                ["8.0", "8.2", "8.4", "8.6", "8.8"][i],
            ));
            let (x, y) = lower[i];
            runs.push(run(
                x - 8,
                y + 14,
                16,
                ["2.0", "2.4", "2.8", "3.2", "3.6"][i],
            ));
            runs.push(run(
                x - 10,
                340,
                20,
                ["2020", "2021", "2022", "2023", "2024"][i],
            ));
        }
        runs.push(run(125, 384, 40, "Imports"));
        runs.push(run(225, 384, 40, "Exports"));
        let strokes = vec![
            line(&upper, blue),
            line(&lower, red),
            line(&[(100, 380), (120, 380)], blue),
            line(&[(200, 380), (220, 380)], red),
        ];
        let t = detect(1, &runs, &strokes, &[], &[], &mut alloc()).expect("reads");
        assert_eq!(t.len(), 1, "{t:?}");
        let t = &t[0];
        assert_eq!((t.rows, t.columns), (6, 3));
        assert_eq!(cell(t, 0, 1).as_deref(), Some("Imports"));
        assert_eq!(cell(t, 0, 2).as_deref(), Some("Exports"));
        assert_eq!(cell(t, 3, 1).as_deref(), Some("8.4"));
        assert_eq!(cell(t, 3, 2).as_deref(), Some("2.8"));
        // A number set between the two lines' third points, nearly as near each, is neither's.
        let mut between = runs.clone();
        let k = between.iter().position(|r| r.text == "2.8").expect("there");
        between[k] = run(192, 243, 16, "2.8");
        let t = detect(1, &between, &strokes, &[], &[], &mut alloc()).expect("reads");
        assert!(t.iter().all(|t| cell(t, 3, 2).is_none()), "{t:?}");
    }

    /// **A legend set in rows names each row's swatch by its own line** (decision #90): a line led
    /// by a swatch of its own is the next entry's name, not the line a name wraps onto.
    #[test]
    fn a_legend_set_in_rows_names_each_swatch_by_its_own_line() {
        let (blue, red) = (rgb(0, 0, 900), rgb(900, 0, 0));
        let upper = [(100, 200), (150, 195), (200, 190), (250, 185), (300, 180)];
        let lower = [(100, 300), (150, 290), (200, 280), (250, 270), (300, 260)];
        let mut runs = Vec::new();
        for i in 0..5 {
            let (x, y) = upper[i];
            runs.push(run(
                x - 8,
                y - 4,
                16,
                ["8.0", "8.2", "8.4", "8.6", "8.8"][i],
            ));
            let (x, y) = lower[i];
            runs.push(run(
                x - 8,
                y + 14,
                16,
                ["2.0", "2.4", "2.8", "3.2", "3.6"][i],
            ));
            runs.push(run(
                x - 10,
                340,
                20,
                ["2020", "2021", "2022", "2023", "2024"][i],
            ));
        }
        runs.push(run(125, 384, 40, "Imports"));
        runs.push(run(125, 398, 40, "Exports"));
        let strokes = vec![
            line(&upper, blue),
            line(&lower, red),
            line(&[(100, 380), (120, 380)], blue),
            line(&[(100, 394), (120, 394)], red),
        ];
        let t = detect(1, &runs, &strokes, &[], &[], &mut alloc()).expect("reads");
        assert_eq!(t.len(), 1, "{t:?}");
        assert_eq!(cell(&t[0], 0, 1).as_deref(), Some("Imports"));
        assert_eq!(cell(&t[0], 0, 2).as_deref(), Some("Exports"));
    }

    /// **A line drawn through its marks is one series**, and a run of marks reads as a line does.
    #[test]
    fn a_line_through_its_marks_is_one_series() {
        let (runs, strokes) = one_line();
        let marks: Vec<Mark> = strokes[0]
            .points
            .iter()
            .map(|&(x, y)| Mark {
                rect: QuantRect {
                    x0: x - 200,
                    y0: y - 200,
                    x1: x + 200,
                    y1: y + 200,
                },
                colour: rgb(0, 0, 900),
            })
            .collect();
        let (s, _) = series(&strokes, &marks).expect("compared");
        assert_eq!(s.len(), 1);
        let t = detect(1, &runs, &[], &marks, &[], &mut alloc()).expect("reads");
        assert_eq!(t.len(), 1);
        assert_eq!(cell(&t[0], 3, 1).as_deref(), Some("4.9"));
    }

    /// **A year set at a point is no value**: a timeline's dates at its marks name times, as
    /// categories do, and read as values they would be a table of dates.
    #[test]
    fn a_year_at_a_point_is_no_value() {
        let (runs, strokes) = one_line();
        let years = ["2007", "2010", "2013", "2016", "2019"];
        let names = ["One", "Two", "Three", "Four", "Five"];
        let runs: Vec<TrackRun<'static>> = runs
            .into_iter()
            .map(|mut r| {
                if let Some(i) = ["4.1", "4.5", "4.9", "5.3", "5.7"]
                    .iter()
                    .position(|t| *t == r.text)
                {
                    r.text = years[i];
                } else if let Some(i) = ["2020", "2021", "2022", "2023", "2024"]
                    .iter()
                    .position(|t| *t == r.text)
                {
                    r.text = names[i];
                }
                r
            })
            .collect();
        assert!(detect(1, &runs, &strokes, &[], &[], &mut alloc())
            .expect("reads")
            .is_empty());
    }

    /// **A series rises left to right and is not level**: a line that turns back on itself — a
    /// shape's outline — or one at a single height — a rule — is no series.
    #[test]
    fn a_line_that_turns_back_or_runs_level_is_no_series() {
        let blue = rgb(0, 0, 900);
        let back = line(&[(100, 300), (200, 250), (150, 200)], blue);
        let level = line(&[(100, 300), (200, 300), (300, 300)], blue);
        let rising = line(&[(100, 300), (200, 250), (300, 200)], blue);
        let (s, _) = series(&[back, level, rising.clone()], &[]).expect("compared");
        assert_eq!(s.len(), 1);
        assert_eq!(s[0].points.len(), rising.points.len());
    }

    /// **A number set beside its point on its height is the point's**, as one over or under it
    /// is.
    #[test]
    fn a_number_beside_its_point_is_read() {
        let points = [(100, 300), (150, 280), (200, 260), (250, 240), (300, 220)];
        let mut runs = vec![run(160, 195, 80, "Wages growth")];
        for (i, &(x, y)) in points.iter().enumerate() {
            runs.push(run(
                x + 4,
                y + 3,
                16,
                ["4.1", "4.5", "4.9", "5.3", "5.7"][i],
            ));
            runs.push(run(
                x - 10,
                340,
                20,
                ["2020", "2021", "2022", "2023", "2024"][i],
            ));
        }
        let t = detect(
            1,
            &runs,
            &[line(&points, rgb(0, 0, 900))],
            &[],
            &[],
            &mut alloc(),
        )
        .expect("reads");
        assert_eq!(t.len(), 1, "{t:?}");
        assert_eq!(cell(&t[0], 2, 1).as_deref(), Some("4.5"));
    }

    /// **A line drawn twice is read once**, so its numbers are not torn between two copies of it;
    /// and **a row of numbers under the plot is no category row**: the row of labels the
    /// categories are read from holds at most half numbers but years.
    #[test]
    fn a_line_drawn_twice_is_read_once_and_numbers_name_no_category() {
        let (mut runs, strokes) = one_line();
        for (i, x) in [100, 150, 200, 250, 300].into_iter().enumerate() {
            runs.push(run(x - 8, 320, 16, ["10", "20", "30", "40", "50"][i]));
        }
        let twice = [strokes.clone(), strokes].concat();
        let t = detect(1, &runs, &twice, &[], &[], &mut alloc()).expect("reads");
        assert_eq!(t.len(), 1, "{t:?}");
        assert_eq!(cell(&t[0], 1, 0).as_deref(), Some("2020"));
        assert_eq!(cell(&t[0], 1, 1).as_deref(), Some("4.1"));
    }

    /// **A number as near two lines' points is neither's**: set midway between them it stands
    /// nearly as near each, and a series that kept it would be guessing.
    /// **A line stroked segment by segment is one line** (decision #89): a producer strokes each
    /// segment on its own, from its right end, and in no order. A stroke of another colour that
    /// starts where the line ends is no more of it, nor is one of its colour running down from it.
    #[test]
    fn a_line_stroked_segment_by_segment_is_one_line() {
        let (mut runs, strokes) = one_line();
        let p = &strokes[0].points;
        let mut segments: Vec<Stroke> = [2, 0, 3, 1]
            .into_iter()
            .map(|i| Stroke {
                points: vec![p[i + 1], p[i]],
                colour: strokes[0].colour,
            })
            .collect();
        segments.push(line(&[(300, 220), (350, 200)], rgb(900, 0, 0)));
        segments.push(line(&[(300, 220), (300, 240)], strokes[0].colour));
        runs.push(run(342, 196, 16, "6.1"));
        runs.push(run(340, 340, 20, "2025"));
        let t = detect(1, &runs, &segments, &[], &[], &mut alloc()).expect("reads");
        assert_eq!(t.len(), 1, "{t:?}");
        assert_eq!((t[0].rows, t[0].columns), (6, 2));
        assert_eq!(cell(&t[0], 1, 1).as_deref(), Some("4.1"));
        assert_eq!(cell(&t[0], 5, 1).as_deref(), Some("5.7"));
    }

    /// [`chained`] as it read every line joined so far for each stroke, before the lines were
    /// held by where they end: each stroke's line, and how many lines it could have joined.
    fn chained_pair_by_pair(strokes: &[Stroke]) -> (Vec<Stroke>, Vec<usize>) {
        let mut order: Vec<Stroke> = strokes
            .iter()
            .filter(|s| s.points.len() >= 2)
            .cloned()
            .collect();
        for s in &mut order {
            if s.points.windows(2).all(|w| w[1].0 < w[0].0) {
                s.points.reverse();
            }
        }
        order.sort_by_key(|s| s.points[0]);
        let (mut out, mut choices): (Vec<Stroke>, Vec<usize>) = (Vec::new(), Vec::new());
        for s in order {
            let start = s.points[0];
            let mut ending = out.iter_mut().filter(|o| {
                let &(x, y) = o.points.last().expect("a line has points");
                o.colour.same(s.colour)
                    && (x - start.0).abs() <= SAME_EDGE
                    && (y - start.1).abs() <= SAME_EDGE
                    && s.points[1].0 > start.0
            });
            match ending.next() {
                Some(o) => {
                    choices.push(1 + ending.count());
                    o.points.extend(&s.points[1..]);
                }
                None => {
                    choices.push(0);
                    out.push(s);
                }
            }
        }
        (out, choices)
    }

    /// **Held by where they end, lines are joined as reading every one for each stroke joined
    /// them**: strokes of two points to four, a few colours and one this reader does not know,
    /// between places a point apart give or take the tolerance and a quantum past it, so a stroke
    /// starts just near enough to several lines' ends and just too far from others, and lines end
    /// left of every stroke to come and right of many.
    #[test]
    fn lines_held_by_their_ends_join_as_pair_by_pair_they_did() {
        let mut seed = 0x2545_f491_4f6c_dd1d_u64;
        let mut next = |bound: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % bound as u64) as usize
        };
        let colours = [
            rgb(0, 0, 900),
            rgb(0, 0, 900),
            rgb(900, 0, 0),
            Fill::UNKNOWN,
        ];
        let (mut read, mut alone, mut chosen) = (0, 0, 0);
        for round in 0..600 {
            let n = 1 + round / 4;
            let (across, down) = (2 + next(12), 1 + next(5));
            let strokes: Vec<Stroke> = (0..n)
                .map(|_| {
                    let mut place = |cells: usize| {
                        100 * next(cells) as i64 + [-51, -50, -1, 0, 0, 1, 50, 51][next(8)]
                    };
                    let mut points: Vec<(i64, i64)> =
                        (0..4).map(|_| (place(across), place(down))).collect();
                    points.truncate([1, 2, 2, 2, 2, 3, 4][next(7)]);
                    // Most run to the right, and some of those are stroked from the right end.
                    match next(4) {
                        0 => {}
                        1 => points.sort_unstable_by_key(|p| Reverse(*p)),
                        _ => points.sort_unstable(),
                    }
                    Stroke {
                        points,
                        colour: colours[next(colours.len())],
                    }
                })
                .collect();
            let (lines, choices) = chained_pair_by_pair(&strokes);
            let plain = |lines: Vec<Stroke>| -> Vec<(Fill, Vec<(i64, i64)>)> {
                lines.into_iter().map(|l| (l.colour, l.points)).collect()
            };
            assert_eq!(plain(chained(&strokes)), plain(lines), "{strokes:?}");
            read += choices.len();
            alone += choices.iter().filter(|&&c| c == 0).count();
            chosen += choices.iter().filter(|&&c| c > 1).count();
        }
        assert!(
            alone > read / 10 && alone < read * 9 / 10 && chosen > read / 20,
            "{alone} alone and {chosen} of several, of {read}"
        );
    }

    /// The series of `runs` and `lines` as they were read, each line compared with every one; and
    /// how many lines were drawn over one, how many series gave way to a line, and how many lines
    /// came within one point of either side of eight in ten.
    fn drawn_once_pair_by_pair(runs: Vec<Series>, lines: Vec<Series>) -> (Vec<Series>, [usize; 4]) {
        let on = |a: &[Point], b: &[Point]| {
            a.iter()
                .filter(|p| {
                    b.iter()
                        .any(|q| (p.0 - q.0).abs() <= SAME_POINT && (p.1 - q.1).abs() <= SAME_POINT)
                })
                .count()
        };
        let (mut out, mut seen) = (runs, [0; 4]);
        for line in lines {
            let points = &line.points;
            let most = out.iter().map(|o| on(points, &o.points)).max();
            let need = (8 * points.len()).div_ceil(10);
            seen[2] += usize::from(most == Some(need));
            seen[3] += usize::from(most == Some(need - 1));
            if out
                .iter()
                .any(|o| 10 * on(points, &o.points) >= 8 * points.len())
            {
                seen[0] += 1;
                continue;
            }
            let before = out.len();
            out.retain(|o| {
                !(on(&o.points, points) == o.points.len() && o.points.len() < points.len())
            });
            seen[1] += before - out.len();
            out.push(line);
        }
        (out, seen)
    }

    /// **Looked up by where their points stand, series are read as comparing every two read
    /// them**: runs of marks, and lines of three points to sixty, most of them one before drawn
    /// again with some points left out or more put in — so drawn twice, drawn through a run of
    /// marks, or longer than one they take the place of — each point moved by nothing, or to just
    /// on or just off where it stood.
    #[test]
    fn series_looked_up_by_their_points_are_read_as_pair_by_pair_they_were() {
        let mut seed = 0x9e37_79b9_7f4a_7c15_u64;
        let mut next = |bound: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % bound as u64) as usize
        };
        let (mut read, mut seen) = (0, [0; 4]);
        for round in 0..400 {
            let mut drawn: Vec<Series> = Vec::new();
            for _ in 0..2 + round % 40 {
                let most = [3, 9, 58][next(3)];
                let count = 3 + next(most);
                let mut fresh = || {
                    let (x, y) = (next(40 * count), next(8));
                    (
                        100 * x as i64 - 2000,
                        200 * y as i64 - 800,
                        next(300) as i64,
                    )
                };
                let mut points: Vec<Point> = (0..count).map(|_| fresh()).collect();
                if !drawn.is_empty() && next(4) > 0 {
                    points.truncate([0, 0, 1, 3][next(4)]);
                    let (again, sure) = (next(drawn.len()), [1, 4, 8, 90][next(4)]);
                    let moved = [[0, 0, 0], [0, 1, -1], [0, 150, -150], [0, 150, 151]][next(4)];
                    for &(x, y, r) in &drawn[again].points {
                        if next(sure + 1) > 0 {
                            let (by, down) = (moved[next(moved.len())], moved[next(moved.len())]);
                            points.push((x + by, y + down, r));
                        }
                    }
                }
                points.sort_unstable();
                let mut last = i64::MIN;
                points.retain(|p| {
                    let apart = p.0 > last.saturating_add(STEP);
                    last = if apart { p.0 } else { last };
                    apart
                });
                if points.len() >= 3 {
                    let colour = rgb(drawn.len() as i32, 0, 0);
                    drawn.push(Series { points, colour });
                }
            }
            let again = |s: &[Series]| -> Vec<Series> {
                let copy = |s: &Series| Series {
                    points: s.points.clone(),
                    colour: s.colour,
                };
                s.iter().map(copy).collect()
            };
            let (runs, lines) = drawn.split_at(next(4).min(drawn.len()));
            let (plain, one) = drawn_once_pair_by_pair(again(runs), again(lines));
            let found =
                drawn_once(again(runs), again(lines).into_iter(), MAX_COMPARED).expect("compared");
            assert_eq!(format!("{found:?}"), format!("{plain:?}"), "{drawn:?}");
            read += lines.len();
            seen.iter_mut().zip(one).for_each(|(a, b)| *a += b);
        }
        assert!(
            seen[0] > read / 5 && seen[1..].iter().all(|&s| s > read / 40),
            "{seen:?} of {read}"
        );
    }

    /// **A line is compared with the series near it, not with every one**: lines from one place,
    /// each to places of its own, are near each other only where they start, and none is compared
    /// with another; nor is one filed where the rest are, for a longer line to ask.
    #[test]
    fn lines_apart_are_not_compared() {
        let mut kept = Kept {
            left: MAX_COMPARED,
            ..Kept::default()
        };
        for i in 0..300 {
            let points = [(0, 0, 0), (1000, 900 * i, 0), (2000, 900 * i + 300, 0)];
            assert!(!kept.under(&points));
            assert!(kept.asked.1.iter().all(|&line| line < kept.asked.0));
            kept.drop_on(&points);
            kept.push(Series {
                points: points.to_vec(),
                colour: rgb(0, 0, 900),
            });
        }
        assert!(kept.once.values().all(|held| held.len() == 1));
        // The same line again is compared with the one it repeats, and with no other.
        assert!(kept.under(&[(0, 0, 0), (1000, 90_000, 0), (2000, 90_300, 0)]));
        let compared = kept.asked.1.iter().filter(|&&line| line == kept.asked.0);
        assert_eq!(compared.count(), 1);
    }

    /// **Two lines are compared once, in one walk along both**, however many points of one are near
    /// the other: a line of a hundred thousand points on one line for its first half and on another
    /// for its second is neither. Compared again for each of its points, or looked along one point
    /// at a time, they take more than forty times as long as this test does.
    #[test]
    fn a_long_line_half_on_each_of_two_is_its_own() {
        let long = |first: i64, second: i64| Series {
            points: (0..100_000)
                .map(|i| (60 * i, if i < 50_000 { first } else { second }, 0))
                .collect(),
            colour: rgb(0, 0, 900),
        };
        let lines = [long(1000, 0), long(0, 0), long(0, 0)];
        let kept = drawn_once(vec![long(0, 1000)], lines.into_iter(), MAX_COMPARED);
        let kept = kept.expect("compared");
        let heights = |s: &Series| (s.points[0].1, s.points[99_999].1);
        let heights: Vec<(i64, i64)> = kept.iter().map(heights).collect();
        assert_eq!(heights, [(0, 1000), (1000, 0), (0, 0)]);
        for i in 0..100_000 {
            assert_eq!(left_of(&kept[0].points, 60 * i), i as usize);
        }
    }

    /// A series through `(x, y)` centipoints.
    fn through(points: impl IntoIterator<Item = (i64, i64)>) -> Series {
        Series {
            points: points.into_iter().map(|(x, y)| (x, y, 0)).collect(),
            colour: rgb(0, 0, 900),
        }
    }

    /// **A page whose lines cost more to compare than it is given reads no series, and one given
    /// enough reads them all** (decision #215): a run of marks, a line drawn over it, which costs
    /// one for the run and three for its points, a longer line that takes its place, the same, and
    /// a line apart from them, which costs nothing.
    #[test]
    fn a_page_given_too_little_reads_no_series_and_given_enough_reads_all() {
        let short = [(0, 0), (1000, 100), (2000, 0)];
        let read = |left: usize| {
            let long = short.into_iter().chain([(3000, 200), (4000, 300)]);
            let apart = short.map(|(x, y)| (x, y + 9000));
            let lines = [through(short), through(long), through(apart)];
            drawn_once(vec![through(short)], lines.into_iter(), left)
        };
        for left in 0..=8 {
            assert!(read(left).is_none(), "{left}");
        }
        for left in [9, 10, MAX_COMPARED] {
            let lengths: Vec<usize> = read(left)
                .expect("enough")
                .iter()
                .map(|s| s.points.len())
                .collect();
            assert_eq!(lengths, [5, 3], "{left}");
        }
    }

    /// **Nothing is compared once a page has spent what it is given** (decision #215), within a
    /// line as between two and within a comparison: a line through a thousand series of three points
    /// is compared with three of them, the last in part, and takes the place of two, as what it is
    /// given ends at the third's last point.
    #[test]
    fn a_line_stops_where_its_page_has_spent_what_it_is_given() {
        let line = through((0..3000).map(|i| (1000 * i, 500 * (i % 2))));
        let kept = |left: usize| {
            let mut kept = Kept {
                left,
                ..Kept::default()
            };
            for three in line.points.chunks(3) {
                kept.push(through(three.iter().map(|p| (p.0, p.1))));
            }
            kept
        };
        let mut asked = kept(1500);
        assert!(!asked.under(&line.points));
        let compared = asked.asked.1.iter().filter(|&&line| line == 1).count();
        assert_eq!((compared, asked.left), (3, 0));
        let mut asked = kept(12);
        asked.drop_on(&line.points);
        let dropped = asked.series.iter().filter(|s| s.is_none()).count();
        assert_eq!((dropped, asked.left), (2, 0));
    }

    /// **Every number a chart prints is some point's** (decision #89): two lines each set their
    /// numbers under their points, and the upper line's stand nearer the lower line's points than
    /// its own. Taken by the nearest point, they read as the lower line's and left its own out;
    /// seated so that every number is, each line keeps its own.
    #[test]
    fn numbers_nearer_another_line_are_seated_with_their_own() {
        let (blue, red) = (rgb(0, 0, 900), rgb(900, 0, 0));
        let upper = [(100, 200), (150, 198), (200, 196), (250, 194), (300, 192)];
        let lower = [(100, 222), (150, 220), (200, 218), (250, 216), (300, 214)];
        let mut runs = Vec::new();
        for i in 0..5 {
            let (x, y) = upper[i];
            runs.push(run(
                x - 8,
                y + 17,
                16,
                ["8.0", "8.2", "8.4", "8.6", "8.8"][i],
            ));
            let (x, y) = lower[i];
            runs.push(run(
                x - 8,
                y + 14,
                16,
                ["2.0", "2.4", "2.8", "3.2", "3.6"][i],
            ));
            runs.push(run(
                x - 10,
                340,
                20,
                ["2020", "2021", "2022", "2023", "2024"][i],
            ));
        }
        runs.push(run(125, 384, 40, "Imports"));
        runs.push(run(225, 384, 40, "Exports"));
        let strokes = vec![
            line(&upper, blue),
            line(&lower, red),
            line(&[(100, 380), (120, 380)], blue),
            line(&[(200, 380), (220, 380)], red),
        ];
        let t = detect(1, &runs, &strokes, &[], &[], &mut alloc()).expect("reads");
        assert_eq!(t.len(), 1, "{t:?}");
        let t = &t[0];
        assert_eq!((t.rows, t.columns), (6, 3));
        assert_eq!(cell(t, 0, 1).as_deref(), Some("Imports"));
        assert_eq!(cell(t, 3, 1).as_deref(), Some("8.4"));
        assert_eq!(cell(t, 3, 2).as_deref(), Some("2.8"));
    }

    /// **A label set across several points names none of them** (decision #89): an axis's last
    /// labels set so close they run together reach over a point beside their own; that point is
    /// not counted against the line, and its number is no row.
    #[test]
    fn a_label_set_across_points_names_none() {
        let points = [
            (100, 300),
            (150, 290),
            (200, 280),
            (250, 270),
            (300, 260),
            (350, 250),
            (400, 240),
        ];
        let mut runs = vec![run(220, 195, 80, "Wages growth")];
        for (i, &(x, y)) in points.iter().enumerate() {
            runs.push(run(
                x - 8,
                y - 4,
                16,
                ["4.1", "4.5", "4.9", "5.3", "5.7", "6.1", "6.5"][i],
            ));
        }
        for (i, year) in ["2020", "2021", "2022", "2023", "2024"]
            .into_iter()
            .enumerate()
        {
            runs.push(run(points[i].0 - 10, 340, 20, year));
        }
        // Under the last point and over the one before it, or under the one before and over the
        // last.
        for x in [345, 335] {
            let mut runs = runs.clone();
            runs.push(run(x, 340, 70, "2025E 2026P"));
            let t = detect(
                1,
                &runs,
                &[line(&points, rgb(0, 0, 900))],
                &[],
                &[],
                &mut alloc(),
            )
            .expect("reads");
            assert_eq!(t.len(), 1, "at {x}: {t:?}");
            assert_eq!(t[0].rows, 6, "at {x}: {t:?}");
            assert!(
                t[0].cells.iter().all(|c| c.text != "2025E 2026P"),
                "at {x}: {t:?}"
            );
        }
    }

    /// **A series' numbers are of one kind** (decision #89): a line printing percentages takes no
    /// number printed without one — a bar's value set under its last point, nearer it than the
    /// line's own number beside it — and a line printing bare numbers takes no percentage.
    #[test]
    fn a_line_takes_numbers_of_its_own_kind() {
        let points = [(100, 300), (150, 280), (200, 260), (250, 240), (300, 220)];
        for (own, stray) in [
            (["4.1%", "4.5%", "4.9%", "5.3%", "5.7%"], "398"),
            (["4.1", "4.5", "4.9", "5.3", "5.7"], "39%"),
        ] {
            let mut runs = vec![run(160, 195, 80, "Wages growth")];
            for (i, &(x, y)) in points.iter().enumerate() {
                if i < 4 {
                    runs.push(run(x - 8, y - 4, 16, own[i]));
                }
                runs.push(run(
                    x - 10,
                    340,
                    20,
                    ["2020", "2021", "2022", "2023", "2024"][i],
                ));
            }
            runs.push(run(305, 224, 20, own[4]));
            runs.push(run(292, 232, 16, stray));
            let t = detect(
                1,
                &runs,
                &[line(&points, rgb(0, 0, 900))],
                &[],
                &[],
                &mut alloc(),
            )
            .expect("reads");
            assert_eq!(t.len(), 1, "{t:?}");
            assert_eq!(cell(&t[0], 5, 1).as_deref(), Some(own[4]), "{stray}");
        }
    }

    /// **Charts stacked down a column read their own axes** (decision #89): two line charts set at
    /// the same places, one above the other, each with its axis under it. Below the lowest point
    /// of every series at those places, the upper one read the lower one's.
    #[test]
    fn stacked_charts_read_their_own_axes() {
        let upper = [(100, 120), (150, 115), (200, 110), (250, 105), (300, 100)];
        let lower = [(100, 270), (150, 265), (200, 260), (250, 255), (300, 250)];
        let mut runs = Vec::new();
        for i in 0..5 {
            let (x, y) = upper[i];
            runs.push(run(
                x - 8,
                y - 4,
                16,
                ["8.0", "8.2", "8.4", "8.6", "8.8"][i],
            ));
            runs.push(run(
                x - 10,
                150,
                20,
                ["2020", "2021", "2022", "2023", "2024"][i],
            ));
            let (x, y) = lower[i];
            runs.push(run(
                x - 8,
                y - 4,
                16,
                ["2.0", "2.4", "2.8", "3.2", "3.6"][i],
            ));
            runs.push(run(
                x - 10,
                300,
                20,
                ["2015", "2016", "2017", "2018", "2019"][i],
            ));
        }
        let strokes = vec![line(&upper, rgb(0, 0, 900)), line(&lower, rgb(900, 0, 0))];
        let t = detect(1, &runs, &strokes, &[], &[], &mut alloc()).expect("reads");
        assert_eq!(t.len(), 2, "{t:?}");
        let top = t
            .iter()
            .find(|t| t.cells.iter().any(|c| c.text == "8.0"))
            .expect("upper");
        assert_eq!(cell(top, 1, 0).as_deref(), Some("2020"));
        assert_eq!(cell(top, 1, 1).as_deref(), Some("8.0"));
    }

    #[test]
    fn a_number_as_near_two_lines_is_neither_s() {
        let upper = [(100, 195), (150, 192), (200, 190), (250, 187), (300, 185)];
        let lower = [(100, 215), (150, 212), (200, 210), (250, 207), (300, 205)];
        let mut runs = Vec::new();
        for i in 0..5 {
            runs.push(run(
                upper[i].0 - 10,
                340,
                20,
                ["2020", "2021", "2022", "2023", "2024"][i],
            ));
            if i == 2 {
                continue;
            }
            let (x, y) = upper[i];
            runs.push(run(
                x - 8,
                y - 4,
                16,
                ["8.0", "8.2", "8.4", "8.6", "8.8"][i],
            ));
            let (x, y) = lower[i];
            runs.push(run(
                x - 8,
                y + 12,
                16,
                ["2.0", "2.4", "2.8", "3.2", "3.6"][i],
            ));
        }
        // Midway between the third points: five points under the upper, five over the lower.
        runs.push(run(192, 203, 16, "5.5"));
        let strokes = vec![line(&upper, rgb(0, 0, 900)), line(&lower, rgb(900, 0, 0))];
        let t = detect(1, &runs, &strokes, &[], &[], &mut alloc()).expect("reads");
        assert_eq!(t.len(), 1, "{t:?}");
        assert_eq!(cell(&t[0], 1, 1).as_deref(), Some("8.0"));
        // The middle category carries no number in either series, so it is no row.
        assert_eq!(t[0].rows, 5, "{t:?}");
        assert!(t[0].cells.iter().all(|c| c.text != "5.5"), "{t:?}");
    }

    /// **A number set on a bar is the bar's**, never a line's.
    #[test]
    fn a_number_on_a_bar_is_no_line_value() {
        let (runs, strokes) = one_line();
        let bars: Vec<QuantRect> = [100, 150, 200, 250, 300]
            .iter()
            .map(|&x| QuantRect {
                x0: (x - 12) * 100,
                y0: 200 * 100,
                x1: (x + 12) * 100,
                y1: 330 * 100,
            })
            .collect();
        assert!(detect(1, &runs, &strokes, &[], &bars, &mut alloc())
            .expect("reads")
            .is_empty());
    }
}
