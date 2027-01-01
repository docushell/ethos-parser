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

//! **Tables from a bar chart's printed labels** — decision #42, and
//! `docs/32-CHART-LABELS-SCOPE.md` §2, which is the rule this file is.
//!
//! A bar chart that prints its numbers states a table: each bar's category set at its base, its
//! value printed on it or at its end, its series named in the legend beside a swatch of its
//! colour. This rule reads that table back, and nothing else: **a value is never read off a bar's
//! length**, so a bar that carries no number leaves its cell empty.
//!
//! # What it reads
//!
//! **Bars**: rectangles the page filled, in a colour this reader knows and not white, a point or
//! more each way — or bars it filled with their ends or corners rounded, or straight lines it
//! stroked a point wide or more (decision #105). **Columns**: bars of one width set end to end, each a colour the one before it
//! is not — a stack, its segments listed from the base out. **A chart**: two or more columns on one base, of one width, side by side,
//! overlapping by a quarter of the narrower's width at most (decision #107); its categories are the
//! columns, one each — or, where the columns' colours repeat with a period of two or more and the
//! gaps inside a period are narrower than between them, each period. Its series are the stack's
//! colours, the period's positions, or the one colour it has — or, where every group holds a bar
//! of a colour every group holds and one of a colour no other group holds, that colour and the bars
//! beside it, a series coloured by category (decision #107).
//!
//! **Labels**: the upright runs no other rule's table holds, joined along a baseline wherever less
//! than half a line height separates them. What the page clips away is neither a bar nor a label
//! (decision #105).
//!
//! # What makes a cell
//!
//! - **A value** is the one number whose centre lies on its bar's segment — or, for a bar of one
//!   segment, the one just beyond its end. A segment that could read two numbers or more sets
//!   aside each that just one other segment reads alone, and reads the one left (decision #104);
//!   where the chart is then refused, it is read with none set aside. A segment left a number on
//!   it and one just past its end reads the one whose reading of the chart stands, and neither
//!   where both readings stand and differ, or neither does (decision #107). A number two cells
//!   could read fills neither.
//! - **A category** is the one label nearest the base under its column or group (vertical) or
//!   beside it (horizontal), with the lines a long label wraps onto. Never a number but a year,
//!   never a label that starts with a value but a range of two, never a line of prose, never one
//!   set on a bar.
//! - **A series** is named by the one label beside a legend swatch of its colour, within five
//!   thousandths (decision #105) — a small rectangle or a dot, never a rounded bar — near this chart
//!   and nearer it than any other bars of that colour; a chart of one colour without one is named
//!   by the title just above it, where that title is a line of its own. A series coloured by
//!   category is named by the one name its colours' swatches carry (decision #107).
//!
//! # What makes it a table and not a coincidence
//!
//! 1. **The numbers agree with the bars in order**: a bar a tenth longer never carries a smaller
//!    number, and one a third longer carries a larger one. A chart is rarely drawn exactly to
//!    scale, so the order is what is asked of it, not a fitted line.
//! 2. **Labels are systematic**: a series keeps its numbers only where six bars in ten of it carry
//!    one. A line's labels drawn over two bars of seven are not those bars' values.
//! 3. **Nothing is read twice**: no label is two categories, no two categories read alike, and no
//!    run is in two tables.
//!
//! # Fabrication is impossible here, not merely avoided
//!
//! A cell holds exactly its label's runs, its text their text concatenated; a cell with nothing
//! printed is not emitted. The table's cells are its labels where the page set them — not boxes
//! tiling a grid — so the lattice cross-check is `NotApplicable`, with that reason.

use ethos_parser_core::{CheckStatus, EngineError, IdAllocator, IdKind, LocatorCheck};

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use crate::latest::Latest;
use crate::tables::{DetectedCell, DetectedTable, QuantRect};
use crate::text_state::{Fill, NEAR_COLOUR};
use crate::tracks::TrackRun;

/// Two edges this close, in centipoints, are one edge: half a point.
pub const SAME_EDGE: i64 = 50;

/// Bars whose bases lie this close, in centipoints, stand on one base.
pub const SAME_BASE: i64 = 60;

/// The smallest bar, each way, in centipoints: one point.
pub const MIN_BAR: i64 = 100;

/// The fewest columns a chart may have, and the fewest rows its table may have.
pub const MIN_BARS: usize = 2;

/// How many bars in ten of a series must carry a number for the series to keep any.
pub const LABELLED_IN_TEN: usize = 6;

/// One filled rectangle, in page space, and the colour it was filled with.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Bar {
    /// The rectangle, top-left system, centipoints.
    pub rect: QuantRect,
    /// Its fill.
    pub fill: Fill,
    /// Whether it was drawn with its ends or corners rounded (decision #88): a bar, and never a
    /// legend's swatch — a rounded bullet set beside a paragraph is drawn so.
    pub rounded: bool,
}

/// Runs joined along a baseline: what a chart prints as one label.
#[derive(Debug)]
pub(crate) struct Label {
    /// Its inked runs left to right, then the spaces drawn between them.
    pub(crate) runs: Vec<usize>,
    pub(crate) x0: i64,
    pub(crate) y0: i64,
    pub(crate) x1: i64,
    pub(crate) y1: i64,
    /// The line's height: the median height of its runs' boxes.
    pub(crate) h: i64,
    /// The baseline.
    pub(crate) base: i64,
    /// What it reads as: the runs' text, a space between two that stand apart with none drawn.
    pub(crate) text: String,
}

impl Label {
    pub(crate) fn cx(&self) -> i64 {
        (self.x0 + self.x1).div_euclid(2)
    }

    pub(crate) fn cy(&self) -> i64 {
        (self.y0 + self.y1).div_euclid(2)
    }

    pub(crate) fn rect(&self) -> QuantRect {
        QuantRect {
            x0: self.x0,
            y0: self.y0,
            x1: self.x1,
            y1: self.y1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Axis {
    /// Bars rising from a base below them.
    Vertical,
    /// Bars running right from a base at their left.
    Horizontal,
}

/// Bars of one width set end to end: a stack, its segments from the base out.
#[derive(Debug, Clone)]
struct Column {
    segs: Vec<usize>,
    /// The span across the bars' direction.
    lo: i64,
    hi: i64,
    /// Where it stands, and where its last segment ends.
    base: i64,
    end: i64,
}

impl Column {
    fn thickness(&self) -> i64 {
        self.hi - self.lo
    }
}

/// Columns on one base: its categories, each one column or one period of columns.
#[derive(Debug)]
struct Chart {
    axis: Axis,
    groups: Vec<Vec<Column>>,
    stacked: bool,
    /// Where the groups were read from their gaps (`-v2`): the series' colours, and each group's
    /// columns' series. `None` where a column's place in its group is its series.
    slots: Option<Slots>,
    /// Whether its columns are each a colour none of the others is (`-v2`): one series whose
    /// colours key its categories, so no title is read as the series' name.
    by_category: bool,
}

/// The series of a chart whose groups were read from their gaps (`-v2`).
#[derive(Debug)]
struct Slots {
    /// The series' colours, in the order their bars stand in a group.
    fills: Vec<Fill>,
    /// For each group, each column's series.
    of: Vec<Vec<usize>>,
}

/// A chart's rows: each a category's labels and its value in each series.
///
/// A row's numbers are held by column, sorted, and only where one was printed (review): a row of
/// every series' cells was quadratic in a chart's bars, where a stacked chart's colours are each a
/// series.
type Rows = Vec<(Vec<usize>, Vec<(usize, usize)>)>;

/// The rows a chart reads, the bar length and number of each value, and the labels they hold.
type Reading = (Rows, Vec<(i64, Value)>, Vec<usize>);

/// A segment's cell, the numbers it could read — each with whether it is set on the segment — and
/// its length.
type Segment = ((usize, usize), Vec<(usize, bool)>, i64);

/// What a chart's table holds before it is built: labels by index.
#[derive(Debug, PartialEq)]
struct Found {
    headers: Vec<Vec<usize>>,
    rows: Rows,
    /// Small multiples' panels (decision #91), left to right: each one's title and how many of the
    /// columns are its. Empty for a chart of one panel.
    panels: Vec<(Vec<usize>, usize)>,
}

/// Every table `bar-labels-v2` finds on one page, top to bottom.
///
/// `page_area` is the page's area in square centipoints: a rectangle a quarter of the page or more
/// is a background, never a bar. `dots` are the small marks the page filled — a dot, a diamond, a
/// small square — which a legend sets beside its names as often as a rectangle (decision #88).
///
/// # Errors
///
/// An id the allocator cannot issue.
pub(crate) fn detect(
    page: u32,
    runs: &[TrackRun<'_>],
    bars: &[Bar],
    dots: &[Bar],
    page_area: i128,
    alloc: &mut IdAllocator,
) -> Result<Vec<DetectedTable>, EngineError> {
    let ink = ink(bars, page_area);
    let charts: Vec<Chart> = [Axis::Vertical, Axis::Horizontal]
        .into_iter()
        .flat_map(|axis| charts(&ink, axis))
        .collect();
    // No chart, no table: the page's labels are read only where a chart could take them.
    if charts.is_empty() {
        return Ok(Vec::new());
    }
    let labels = labels(runs);
    let rects: Vec<QuantRect> = charts.iter().map(|c| bars_box(c, &ink)).collect();
    let boxes: Vec<(QuantRect, Fill)> = charts
        .iter()
        .zip(&rects)
        .flat_map(|(c, &b)| fills(c, &ink).into_iter().map(move |f| (b, f)))
        .collect();
    let mut reach = Reach::of(&labels, &ink, dots, &boxes);
    let mut read: Vec<Option<Found>> = charts
        .iter()
        .map(|c| table(c, &labels, &mut reach, &ink, dots, &boxes, &[], (&[], None)))
        .collect();
    small_multiples(
        (&charts, &rects),
        &mut read,
        &labels,
        &mut reach,
        &ink,
        dots,
        &boxes,
    );
    let mut found: Vec<Found> = read.into_iter().flatten().collect();
    // No run is in two tables: where two read the same labels, the one with more cells stands.
    found.sort_by_key(|f| std::cmp::Reverse(cells_of(f).len()));
    // Marked (review), where reading every label taken for each was quadratic in a page's cells.
    let mut taken = vec![false; labels.len()];
    let mut kept: Vec<Found> = Vec::new();
    for f in found {
        let mine = cells_of(&f);
        if mine.iter().any(|&l| taken[l]) {
            continue;
        }
        for l in mine {
            taken[l] = true;
        }
        kept.push(f);
    }
    let mut tables = kept
        .iter()
        .map(|f| build(page, f, &labels, runs, alloc))
        .collect::<Result<Vec<_>, _>>()?;
    tables.sort_by_key(|t| (t.rect.y0, t.rect.x0));
    Ok(tables)
}

/// The bars of every chart the rule finds on a page, whether or not it reads a table from them
/// (`point-labels-v1`): a number set on a bar is the bar's, never a line's.
pub(crate) fn chart_bars(bars: &[Bar], page_area: i128) -> Vec<QuantRect> {
    let ink = ink(bars, page_area);
    [Axis::Vertical, Axis::Horizontal]
        .into_iter()
        .flat_map(|axis| charts(&ink, axis))
        .flat_map(|c| c.groups.into_iter().flatten().flat_map(|col| col.segs))
        .map(|s| ink[s].rect)
        .collect()
}

/// The labels a table reads: headers, categories, values.
fn cells_of(f: &Found) -> Vec<usize> {
    let mut out: Vec<usize> = f.headers.iter().flatten().copied().collect();
    out.extend(f.panels.iter().flat_map(|p| p.0.iter().copied()));
    for (category, values) in &f.rows {
        out.extend(category);
        out.extend(values.iter().map(|v| v.1));
    }
    out
}

/// The page's labels: upright runs no other rule's table holds, by line, joined wherever less than
/// half the line's height separates one run's ink from the next.
pub(crate) fn labels(runs: &[TrackRun<'_>]) -> Vec<Label> {
    let mut order: Vec<usize> = (0..runs.len())
        .filter(|&i| {
            !runs[i].claimed && !runs[i].text.trim().is_empty() && crate::tracks::upright(&runs[i])
        })
        .collect();
    order.sort_by_key(|&i| (runs[i].y, runs[i].x, i));
    let height = |i: usize| runs[i].rect.map_or(0, |b| b.y1 - b.y0);
    let mut lines: Vec<(i64, i64, Vec<usize>)> = Vec::new();
    for i in order {
        let h = height(i);
        match lines.last_mut() {
            Some((y, lh, members)) if 10 * (runs[i].y - *y).abs() <= 3 * h.max(*lh) => {
                members.push(i);
                *lh = (*lh).max(h);
            }
            _ => lines.push((runs[i].y, h, vec![i])),
        }
    }
    let mut out = Vec::new();
    for (base, _, mut members) in lines {
        members.sort_by_key(|&i| (runs[i].rect.map_or(0, |b| b.x0), i));
        let mut hs: Vec<i64> = members.iter().map(|&i| height(i)).collect();
        hs.sort_unstable();
        let h = hs[hs.len() / 2];
        let mut current: Option<Label> = None;
        for i in members {
            let Some(b) = runs[i].rect else { continue };
            match current.as_mut() {
                Some(l) if 2 * (b.x0 - l.x1) <= h => {
                    let prev = *l.runs.last().expect("a label holds a run");
                    if 100 * (b.x0 - l.x1) > 12 * h
                        && !runs[prev].text.ends_with(char::is_whitespace)
                        && !runs[i].text.starts_with(char::is_whitespace)
                    {
                        l.text.push(' ');
                    }
                    l.text.push_str(runs[i].text);
                    l.runs.push(i);
                    l.x1 = l.x1.max(b.x1);
                    l.y0 = l.y0.min(b.y0);
                    l.y1 = l.y1.max(b.y1);
                }
                _ => {
                    out.extend(current.take());
                    current = Some(Label {
                        runs: vec![i],
                        x0: b.x0,
                        y0: b.y0,
                        x1: b.x1,
                        y1: b.y1,
                        h,
                        base,
                        text: runs[i].text.to_string(),
                    });
                }
            }
        }
        out.extend(current);
    }
    // A space the page drew as a run of its own, inside a label on its line, is that label's: the
    // tracks rule's cells hold theirs the same way, and the cell's text is then the words it draws.
    for (i, l) in spaces_within(runs, &out) {
        out[l].runs.push(i);
    }
    for l in &mut out {
        l.text = l.text.split_whitespace().collect::<Vec<_>>().join(" ");
    }
    out
}

/// Each run that is a space alone and stands in a label on its line, and the first such label.
///
/// `labels` are as [`labels`] sets them: line by line downward, each line's left to right with no
/// two touching. Each line finds its own spaces, where every space read every label (review). A
/// space is read by few lines: a line starts further below the last one's baseline than that one
/// reaches, so one line above a space reaches it, and of those below it that do, each stands over
/// twice as far down as the one before.
fn spaces_within(runs: &[TrackRun<'_>], labels: &[Label]) -> BTreeMap<usize, usize> {
    let mut spaces: Vec<usize> = (0..runs.len())
        .filter(|&i| !runs[i].claimed && runs[i].text.trim().is_empty() && !runs[i].text.is_empty())
        .collect();
    spaces.sort_by_key(|&i| runs[i].y);
    let mut held = BTreeMap::new();
    let mut first = 0;
    for line in labels.chunk_by(|a, b| a.base == b.base) {
        let (base, h) = (line[0].base, line[0].h);
        let from = spaces.partition_point(|&i| 10 * (runs[i].y - base) < -3 * h);
        for &i in &spaces[from..] {
            if 10 * (runs[i].y - base) > 3 * h {
                break;
            }
            let x = runs[i].x;
            let before = line.partition_point(|l| l.x0 < x);
            if before > 0 && x < line[before - 1].x1 {
                held.entry(i).or_insert(first + before - 1);
            }
        }
        first += line.len();
    }
    held
}

/// The rectangles that can be bars: filled in a known colour that is not white, a point or more
/// each way, under a quarter of the page — each drawn twice counted once.
fn ink(bars: &[Bar], page_area: i128) -> Vec<Bar> {
    let mut cand: Vec<Bar> = bars
        .iter()
        .copied()
        .filter(|b| {
            let r = b.rect;
            b.fill.count != 0
                && !b.fill.is_white()
                && r.x1 - r.x0 >= MIN_BAR
                && r.y1 - r.y0 >= MIN_BAR
                && 4 * i128::from(r.x1 - r.x0) * i128::from(r.y1 - r.y0) < page_area
        })
        .collect();
    cand.sort_by_key(|b| (b.fill, b.rect.x0, b.rect.y0, b.rect.x1, b.rect.y1));
    let mut out: Vec<Bar> = Vec::new();
    // The bars kept of this colour whose left edge stands within `SAME_EDGE` of the next's: those
    // from `start`. Read one by one while few; past `SCAN`, each in a cell `SAME_EDGE + 1` on a side
    // by its other three edges, until none is left (review): a bar drawn twice lies in the cell of
    // the one it repeats or in one beside it, where reading every bar kept of the colour with that
    // left edge was quadratic in a page's bars.
    let mut start = 0;
    let mut cells: HashMap<[i64; 3], Vec<usize>> = HashMap::new();
    let cell = |r: QuantRect| [r.y0, r.x1, r.y1].map(|v| v.div_euclid(SAME_EDGE + 1));
    for b in cand {
        while start < out.len()
            && !(out[start].fill == b.fill && b.rect.x0 - out[start].rect.x0 <= SAME_EDGE)
        {
            if !cells.is_empty() {
                let key = cell(out[start].rect);
                let held = cells.get_mut(&key).expect("a kept bar has a cell");
                held.retain(|&o| o != start);
                if held.is_empty() {
                    cells.remove(&key);
                }
            }
            start += 1;
        }
        if cells.is_empty() && out.len() - start > SCAN {
            for (k, o) in out.iter().enumerate().skip(start) {
                cells.entry(cell(o.rect)).or_default().push(k);
            }
        }
        let repeats = |k: QuantRect| {
            (k.y0 - b.rect.y0).abs() <= SAME_EDGE
                && (k.x1 - b.rect.x1).abs() <= SAME_EDGE
                && (k.y1 - b.rect.y1).abs() <= SAME_EDGE
        };
        let [a, c, e] = cell(b.rect);
        let twice = if cells.is_empty() {
            out[start..].iter().any(|k| repeats(k.rect))
        } else {
            (-1..=1).any(|i| {
                (-1..=1).any(|j| {
                    (-1..=1).any(|l| {
                        cells
                            .get(&[a + i, c + j, e + l])
                            .is_some_and(|held| held.iter().any(|&o| repeats(out[o].rect)))
                    })
                })
            })
        };
        if !twice {
            if !cells.is_empty() {
                cells.entry([a, c, e]).or_default().push(out.len());
            }
            out.push(b);
        }
    }
    out
}

/// How many bars a scan reads one by one before it files them by cell: fewer in tests, so they
/// reach the cells with few bars.
const SCAN: usize = if cfg!(test) { 4 } else { 256 };

/// The span of a bar across `axis`, and its extent along it.
fn span(b: &Bar, axis: Axis) -> ((i64, i64), (i64, i64)) {
    let r = b.rect;
    match axis {
        Axis::Vertical => ((r.x0, r.x1), (r.y0, r.y1)),
        Axis::Horizontal => ((r.y0, r.y1), (r.x0, r.x1)),
    }
}

/// Stacks: bars sharing one span across `axis`, set end to end along it.
fn columns(ink: &[Bar], axis: Axis) -> Vec<Column> {
    let mut order: Vec<usize> = (0..ink.len()).collect();
    order.sort_by_key(|&i| (span(&ink[i], axis), i));
    let mut groups: Vec<Vec<usize>> = Vec::new();
    // The groups whose first bar's span starts within `SAME_EDGE` of the next bar's, by where it
    // ends (review): a bar joins the newest of them ending within `SAME_EDGE` of it, where reading
    // every such group for each bar was quadratic in a page's bars.
    let mut open: BTreeSet<(i64, usize)> = BTreeSet::new();
    let mut closed = 0;
    for i in order {
        let (lo, hi) = span(&ink[i], axis).0;
        while closed < groups.len() && span(&ink[groups[closed][0]], axis).0 .0 < lo - SAME_EDGE {
            open.remove(&(span(&ink[groups[closed][0]], axis).0 .1, closed));
            closed += 1;
        }
        let home = open
            .range((hi - SAME_EDGE, 0)..=(hi + SAME_EDGE, usize::MAX))
            .map(|&(_, g)| g)
            .max();
        match home {
            Some(g) => groups[g].push(i),
            None => {
                open.insert((hi, groups.len()));
                groups.push(vec![i]);
            }
        }
    }
    let mut out = Vec::new();
    for mut g in groups {
        g.sort_by_key(|&i| (span(&ink[i], axis).1, i));
        let mut chains: Vec<Vec<usize>> = Vec::new();
        for i in g {
            match chains.last_mut() {
                // A stack's segments are its series: two touching segments of one colour are a
                // row of shaded cells or a bar drawn in pieces, never one stack.
                Some(c)
                    if (span(&ink[i], axis).1 .0
                        - span(&ink[*c.last().expect("a chain holds a bar")], axis)
                            .1
                             .1)
                        .abs()
                        <= SAME_EDGE
                        && !ink[i]
                            .fill
                            .same(ink[*c.last().expect("a chain holds a bar")].fill) =>
                {
                    c.push(i)
                }
                _ => chains.push(vec![i]),
            }
        }
        for c in chains {
            let (lo, hi) = span(&ink[c[0]], axis).0;
            let first = span(&ink[c[0]], axis).1;
            let last = span(&ink[*c.last().expect("a chain holds a bar")], axis).1;
            out.push(match axis {
                Axis::Vertical => Column {
                    base: last.1,
                    end: first.0,
                    segs: c.into_iter().rev().collect(),
                    lo,
                    hi,
                },
                Axis::Horizontal => Column {
                    base: first.0,
                    end: last.1,
                    segs: c,
                    lo,
                    hi,
                },
            });
        }
    }
    out
}

/// The charts along `axis`: columns on one base, of one width, side by side, grouped into their
/// categories.
fn charts(ink: &[Bar], axis: Axis) -> Vec<Chart> {
    let mut cols = columns(ink, axis);
    cols.sort_by_key(|c| (c.base, c.lo));
    let mut bases: Vec<Vec<Column>> = Vec::new();
    for c in cols {
        match bases.last_mut() {
            Some(b) if (c.base - b[0].base).abs() <= SAME_BASE => b.push(c),
            _ => bases.push(vec![c]),
        }
    }
    let mut out = Vec::new();
    for mut b in bases {
        b.sort_by_key(|c| (c.lo, c.hi));
        let mut runs: Vec<Vec<Column>> = Vec::new();
        for c in b {
            let split = runs.last().and_then(|r| r.last()).is_none_or(|a| {
                let gap = c.lo - a.hi;
                let (ta, tc) = (a.thickness(), c.thickness());
                // Decision #107: bars side by side may overlap, by a quarter of the narrower's width
                // at most.
                (gap < -SAME_EDGE && 4 * -gap > ta.min(tc))
                    || gap > 4 * ta.max(tc)
                    || 100 * (ta - tc).abs() > 15 * ta.max(tc)
            });
            if split {
                runs.push(vec![c]);
            } else {
                runs.last_mut().expect("a run to join").push(c);
            }
        }
        for run in runs.into_iter().filter(|r| r.len() >= MIN_BARS) {
            let lengths: Vec<i64> = run.iter().map(|c| (c.end - c.base).abs()).collect();
            let (min, max) = (
                lengths.iter().min().copied().unwrap_or(0),
                lengths.iter().max().copied().unwrap_or(0),
            );
            let stacked = run.iter().any(|c| c.segs.len() > 1);
            if !stacked && 100 * (max - min) < max {
                continue; // every bar one length and one segment: shading, not data
            }
            let colours: Vec<Fill> = run.iter().map(|c| ink[c.segs[0]].fill).collect();
            // `-v2`: three columns or more, each a colour none of the others is, are one series
            // coloured by category.
            let each_its_own = !stacked && run.len() >= 3 && distinct(&colours);
            if stacked || colours.iter().all(|&f| f.same(colours[0])) || each_its_own {
                out.push(Chart {
                    axis,
                    groups: run.into_iter().map(|c| vec![c]).collect(),
                    stacked,
                    slots: None,
                    by_category: each_its_own,
                });
                continue;
            }
            // Bars side by side per category: the shortest period whose colours repeat exactly.
            let before = out.len();
            for n in 2..=run.len() / 2 {
                // A period divides the run (review): its colours are sorted only then, where sorting
                // them for every length was quadratic in the run's bars.
                if run.len() % n != 0 {
                    continue;
                }
                let mut distinct = colours[..n].to_vec();
                distinct.sort_unstable();
                distinct.dedup();
                if distinct.len() != n || !(0..run.len()).all(|i| colours[i].same(colours[i % n])) {
                    continue;
                }
                let groups: Vec<Vec<Column>> = run.chunks(n).map(<[Column]>::to_vec).collect();
                let inner = groups
                    .iter()
                    .flat_map(|g| g.windows(2).map(|w| w[1].lo - w[0].hi))
                    .max()
                    .unwrap_or(0);
                let outer = groups
                    .windows(2)
                    .map(|w| w[1][0].lo - w[0][n - 1].hi)
                    .min()
                    .unwrap_or(0);
                if outer > inner {
                    out.push(Chart {
                        axis,
                        groups,
                        stacked: false,
                        slots: None,
                        by_category: false,
                    });
                }
                break;
            }
            // `-v2`: no period — a bar left out of a group, or a group set in colours of its own —
            // and the groups are read from the gaps between them.
            if out.len() == before {
                out.extend(gap_groups(run, &colours, axis));
            }
        }
    }
    out
}

/// The groups of a run of columns read from the gaps between them (`-v2`), where no period of
/// colours holds: a gap more than twice the widest of the narrow ones — within half the narrowest
/// again, and half a point — ends a group. Two groups or more, one of two columns or more. A
/// series is a colour two groups or more hold, its place the mean of its first places there; a
/// column of another colour takes the series of its place, only in a group holding one column per
/// series. No group holds two columns of one series.
fn gap_groups(run: Vec<Column>, colours: &[Fill], axis: Axis) -> Option<Chart> {
    let gaps: Vec<i64> = run.windows(2).map(|w| w[1].lo - w[0].hi).collect();
    let narrowest = *gaps.iter().min()?;
    let inside = narrowest.max(0) * 3 / 2 + SAME_EDGE;
    let widest_inside = gaps
        .iter()
        .copied()
        .filter(|&g| g <= inside)
        .max()
        .unwrap_or(narrowest);
    let between = gaps.iter().copied().filter(|&g| g > inside).min()?;
    if between <= 2 * widest_inside.max(SAME_EDGE) {
        return None;
    }
    let mut groups: Vec<Vec<usize>> = vec![vec![0]];
    for (i, &g) in gaps.iter().enumerate() {
        if g > inside {
            groups.push(Vec::new());
        }
        groups.last_mut().expect("a group").push(i + 1);
    }
    if groups.len() < MIN_BARS || groups.iter().all(|g| g.len() < 2) {
        return None;
    }
    // Each colour: the groups holding it, and the sum of its first places there. A known colour is
    // looked up (review), where reading the group's and every colour seen was quadratic in a run's
    // bars; an unknown one is one series with nothing.
    let mut seen: Vec<(Fill, usize, usize)> = Vec::new();
    let mut entry: HashMap<Fill, usize> = HashMap::new();
    for g in &groups {
        let mut here: HashSet<Fill> = HashSet::new();
        for (place, &k) in g.iter().enumerate() {
            let f = colours[k];
            if f.count != 0 && !here.insert(f) {
                continue; // a group counts once
            }
            match (f.count != 0).then(|| entry.get(&f)).flatten() {
                Some(&c) => {
                    seen[c].1 += 1;
                    seen[c].2 += place;
                }
                None => {
                    if f.count != 0 {
                        entry.insert(f, seen.len());
                    }
                    seen.push((f, 1, place));
                }
            }
        }
    }
    let mut series: Vec<(Fill, usize, usize)> = seen.into_iter().filter(|c| c.1 >= 2).collect();
    // Decision #107: one colour every group holds, and beside it in each group of two a bar of a
    // colour no other group holds — a series coloured by category, the colour at its place in the
    // first group standing for it; the others take the series of their places.
    if let [shared] = series[..] {
        if shared.1 == groups.len() && groups.iter().all(|g| g.len() == 2) {
            if let Some(place) = groups[0].iter().position(|&k| !colours[k].same(shared.0)) {
                series.push((colours[groups[0][place]], 1, place));
            }
        }
    }
    if series.len() < 2 {
        return None;
    }
    // By mean place, compared without dividing: a/b against c/d as a·d against c·b.
    series.sort_by(|a, b| (a.2 * b.1).cmp(&(b.2 * a.1)));
    let fills: Vec<Fill> = series.iter().map(|s| s.0).collect();
    let column = first_of(&fills);
    let mut of: Vec<Vec<usize>> = Vec::with_capacity(groups.len());
    for g in &groups {
        let mut slot = Vec::with_capacity(g.len());
        for (place, &k) in g.iter().enumerate() {
            match column.get(&colours[k]) {
                Some(&s) => slot.push(s),
                None if g.len() == fills.len() => slot.push(place),
                None => return None,
            }
        }
        let mut sorted = slot.clone();
        sorted.sort_unstable();
        if sorted.windows(2).any(|w| w[0] == w[1]) {
            return None;
        }
        of.push(slot);
    }
    let mut run: Vec<Option<Column>> = run.into_iter().map(Some).collect();
    Some(Chart {
        axis,
        groups: groups
            .iter()
            .map(|g| {
                g.iter()
                    .map(|&k| run[k].take().expect("each column once"))
                    .collect()
            })
            .collect(),
        stacked: false,
        slots: Some(Slots { fills, of }),
        by_category: false,
    })
}

/// A chart's series: the stack's colours from the base out, the period's positions, or its one
/// colour.
fn series(chart: &Chart, ink: &[Bar]) -> Vec<Fill> {
    if let Some(slots) = &chart.slots {
        return slots.fills.clone();
    }
    if chart.stacked {
        let mut out: Vec<Fill> = Vec::new();
        let mut known: HashSet<Fill> = HashSet::new();
        for c in chart.groups.iter().flatten() {
            for &s in &c.segs {
                let f = ink[s].fill;
                if f.count == 0 || known.insert(f) {
                    out.push(f);
                }
            }
        }
        out
    } else {
        chart.groups[0]
            .iter()
            .map(|c| ink[c.segs[0]].fill)
            .collect()
    }
}

fn fills(chart: &Chart, ink: &[Bar]) -> Vec<Fill> {
    series(chart, ink)
}

/// Whether no two of `colours` are one series ([`Fill::same`]): each known colour once. Looked up
/// (review), where reading every colour before each was quadratic in a run's bars.
fn distinct(colours: &[Fill]) -> bool {
    let mut seen: HashSet<Fill> = HashSet::new();
    colours.iter().all(|f| f.count == 0 || seen.insert(*f))
}

/// Each known colour of `colours` and where it first stands: the place `position` with
/// [`Fill::same`] finds, looked up (review).
fn first_of(colours: &[Fill]) -> HashMap<Fill, usize> {
    let mut at: HashMap<Fill, usize> = HashMap::new();
    for (i, f) in colours.iter().enumerate() {
        if f.count != 0 {
            at.entry(*f).or_insert(i);
        }
    }
    at
}

/// The box of a chart's bars.
fn bars_box(chart: &Chart, ink: &[Bar]) -> QuantRect {
    let mut b: Option<QuantRect> = None;
    for &s in chart.groups.iter().flatten().flat_map(|c| &c.segs) {
        let r = ink[s].rect;
        b = Some(match b {
            Some(a) => QuantRect {
                x0: a.x0.min(r.x0),
                y0: a.y0.min(r.y0),
                x1: a.x1.max(r.x1),
                y1: a.y1.max(r.y1),
            },
            None => r,
        });
    }
    b.expect("a chart has bars")
}

/// The labels a reading's cells and names hold: its own, and the panels' titles other cells hold
/// (decision #91), each sorted.
#[derive(Debug, Clone, Copy)]
struct Held<'a> {
    own: &'a [usize],
    taken: &'a [usize],
}

impl Held<'_> {
    fn has(self, k: usize) -> bool {
        self.own.binary_search(&k).is_ok() || self.taken.binary_search(&k).is_ok()
    }
}

/// The box round two boxes.
fn union(a: QuantRect, r: QuantRect) -> QuantRect {
    QuantRect {
        x0: a.x0.min(r.x0),
        y0: a.y0.min(r.y0),
        x1: a.x1.max(r.x1),
        y1: a.y1.max(r.y1),
    }
}

/// The table a chart prints, or `None` where it does not print one.
///
/// `shared` are the categories of the panel to its left, where this chart is a panel of small
/// multiples (decision #91), and `taken` the labels other cells hold — the panels' titles, sorted —
/// and their box.
///
/// Decision #104: a chart is read first with the numbers other segments read alone set aside
/// ([`seated`]); where that reading is refused, it is read with none set aside.
///
/// Decision #107: a segment left a number set on it and one just past its end reads the one whose
/// reading of the chart stands. The chart is read with each such segment taking the number on it,
/// and with each taking the one past its end: where one reading stands, or both read alike, it is
/// taken; where both stand and differ, or neither does, each such segment reads neither — a line's
/// numbers set on the bars it crosses agree with their order as well as the bars' own do.
#[allow(clippy::too_many_arguments)]
fn table(
    chart: &Chart,
    labels: &[Label],
    reach: &mut Reach,
    ink: &[Bar],
    dots: &[Bar],
    boxes: &[(QuantRect, Fill)],
    shared: &[Vec<usize>],
    taken: (&[usize], Option<QuantRect>),
) -> Option<Found> {
    let mut read = |aside: bool, prefer: Option<bool>| {
        reading(
            chart, labels, reach, ink, dots, boxes, shared, taken, aside, prefer,
        )
    };
    [true, false].into_iter().find_map(|aside| {
        match (read(aside, Some(true)), read(aside, Some(false))) {
            (Some(on), Some(past)) if on == past => Some(on),
            (Some(on), None) => Some(on),
            (None, Some(past)) => Some(past),
            _ => read(aside, None),
        }
    })
}

/// [`table`]'s reading of a chart, `aside` whether a segment sets aside the numbers other
/// segments read alone, and `prefer` which of a number set on a segment and one just past its end
/// the segment takes ([`seated`]).
#[allow(clippy::too_many_arguments)]
fn reading(
    chart: &Chart,
    labels: &[Label],
    reach: &mut Reach,
    ink: &[Bar],
    dots: &[Bar],
    boxes: &[(QuantRect, Fill)],
    shared: &[Vec<usize>],
    (taken, around): (&[usize], Option<QuantRect>),
    aside: bool,
    prefer: Option<bool>,
) -> Option<Found> {
    let axis = chart.axis;
    let groups = &chart.groups;
    let series = series(chart, ink);
    let column = first_of(&series);
    let gap = gap(chart);

    // Values: the one number on each segment, or just beyond a single bar's end.
    let mut segments: Vec<Segment> = Vec::new();
    for (gi, g) in groups.iter().enumerate() {
        for (ci, c) in g.iter().enumerate() {
            for &s in &c.segs {
                let r = ink[s].rect;
                let col = if chart.stacked {
                    *column.get(&ink[s].fill).expect("every colour is a series")
                } else if let Some(slots) = &chart.slots {
                    slots.of[gi][ci]
                } else {
                    ci
                };
                let picks = picks(axis, r, c, labels, reach);
                let length = match axis {
                    Axis::Vertical => r.y1 - r.y0,
                    Axis::Horizontal => r.x1 - r.x0,
                };
                segments.push(((gi, col), picks, length));
            }
        }
    }
    let mut cells = seated(segments, aside, prefer);
    // A number two cells could read fills neither.
    let mut readers: std::collections::BTreeMap<usize, usize> = std::collections::BTreeMap::new();
    for &(_, k, _) in &cells {
        *readers.entry(k).or_default() += 1;
    }
    cells.retain(|&(_, k, _)| readers[&k] == 1);
    // A series keeps its numbers only where most of its bars carry one. Its bars and numbers are
    // counted in one pass (review), where counting them for each series was quadratic in a chart's
    // bars.
    let mut bars_in = vec![0usize; series.len()];
    if chart.stacked {
        let mut each: HashMap<Fill, usize> = HashMap::new();
        for &s in groups.iter().flatten().flat_map(|c| &c.segs) {
            if ink[s].fill.count != 0 {
                *each.entry(ink[s].fill).or_default() += 1;
            }
        }
        for (n, colour) in bars_in.iter_mut().zip(&series) {
            *n = each.get(colour).copied().unwrap_or(0);
        }
    } else if let Some(slots) = &chart.slots {
        for of in &slots.of {
            let mut held = of.clone();
            held.sort_unstable();
            held.dedup();
            for col in held {
                if let Some(n) = bars_in.get_mut(col) {
                    *n += 1;
                }
            }
        }
    } else {
        for g in groups {
            for n in bars_in.iter_mut().take(g.len()) {
                *n += 1;
            }
        }
    }
    let mut carried = vec![0usize; series.len()];
    for c in &cells {
        if let Some(n) = carried.get_mut(c.0 .1) {
            *n += 1;
        }
    }
    let dropped: Vec<bool> = carried
        .iter()
        .zip(&bars_in)
        .map(|(&carried, &bars_in)| 10 * carried < LABELLED_IN_TEN * bars_in)
        .collect();
    cells.retain(|c| !dropped.get(c.0 .1).copied().unwrap_or(false));
    // Each group's numbers, and its cells, looked up (review), where reading every cell for each
    // group was quadratic in a chart's bars.
    let mut values_of: Vec<Vec<(usize, usize)>> = vec![Vec::new(); groups.len()];
    let mut in_group: Vec<Vec<usize>> = vec![Vec::new(); groups.len()];
    for (i, c) in cells.iter().enumerate() {
        if c.0 .1 < series.len() {
            values_of[c.0 .0].push((c.0 .1, c.1));
        }
        in_group[c.0 .0].push(i);
    }
    // Each column's first number.
    for v in &mut values_of {
        v.sort_by_key(|c| c.0);
        v.dedup_by_key(|c| c.0);
    }

    // Categories, and the rows they open.
    let bars = bars_box(chart, ink);
    let heights = Heights::of(shared, labels);
    let mut read_rows = |wraps: bool| -> Option<Reading> {
        let mut rows: Rows = Vec::new();
        let mut points: Vec<(i64, Value)> = Vec::new();
        // The labels it reads; the panels' titles, held as well, are kept apart (review), where
        // copying them into each panel's reading was quadratic in a row's panels.
        let mut used: Vec<usize> = Vec::new();
        let mut held: HashSet<usize> = HashSet::new();
        for (gi, g) in groups.iter().enumerate() {
            let (lo, hi, base) = (g[0].lo, g[g.len() - 1].hi, g[0].base);
            let category = match axis {
                Axis::Vertical => {
                    let below = at_base(axis, (lo, hi, base), gap, labels, reach);
                    below_label(labels, below, (lo - gap / 2, hi + gap / 2), wraps)
                        .filter(|lab| 2 * (labels[lab[0]].y0 - base) <= 5 * labels[lab[0]].h)
                }
                // Decision #91: a panel of small multiples reads the categories of the panel to its
                // left, each the one at its group's height.
                Axis::Horizontal if !shared.is_empty() => {
                    heights.at(shared, (lo - gap / 4, hi + gap / 4)).cloned()
                }
                Axis::Horizontal => {
                    let left = at_base(axis, (lo, hi, base), gap, labels, reach);
                    beside_label(labels, left)
                }
            };
            let Some(category) = category else { continue };
            let text = joined(labels, &category);
            if (number(&text).is_some() && !is_year(&text))
                || starts_with_value(&text)
                || prose(&text)
                || category
                    .iter()
                    .any(|&k| on_ink(&labels[k], ink, bars, reach))
            {
                continue;
            }
            let values = values_of[gi].clone();
            if values.is_empty() {
                continue;
            }
            if category
                .iter()
                .any(|k| held.contains(k) || taken.binary_search(k).is_ok())
            {
                return None; // one label read for two categories
            }
            used.extend(&category);
            held.extend(&category);
            for c in in_group[gi].iter().map(|&i| &cells[i]) {
                if let Some(v) = number(&labels[c.1].text) {
                    points.push((c.2, v));
                }
            }
            rows.push((category, values));
        }
        Some((rows, points, used))
    };
    let repeats = |rows: &Rows| {
        let mut texts: Vec<String> = rows.iter().map(|(c, _)| joined(labels, c)).collect();
        texts.sort_unstable();
        texts.dedup();
        texts.len() != rows.len()
    };
    let (mut rows, mut points, mut used) = read_rows(false)?;
    // Decision #92: where two categories' first lines read alike, each reads the lines it wraps
    // onto.
    if repeats(&rows) {
        if let Some(wrapped) = read_rows(true) {
            (rows, points, used) = wrapped;
        }
    }
    if rows.len() < MIN_BARS {
        return None;
    }
    if repeats(&rows) || !in_order(&points) {
        return None;
    }
    used.extend(rows.iter().flat_map(|(_, v)| v.iter().map(|c| c.1)));

    // Headers: the legend's names for the series' colours; a chart of one colour without one takes
    // the title above it.
    // `-v2`: a legend's distance is from the chart and the labels it read, so a legend set beyond
    // the categories is as near as one set beside the bars.
    // The panels' titles' among them, their box taken once a row.
    let near = used
        .iter()
        .map(|&k| labels[k].rect())
        .chain(around)
        .fold(bars, union);
    // Decision #107: a series coloured by category — its bars each a colour of its own — is named
    // by the one name its colours' swatches carry, and by none where they carry several.
    // Each series' colours, gathered in one pass (review), where gathering them for each series was
    // quadratic in a chart's bars.
    let mut palettes: Vec<Vec<Fill>> = Vec::new();
    if let Some(slots) = &chart.slots {
        palettes = vec![Vec::new(); series.len()];
        for (g, of) in groups.iter().zip(&slots.of) {
            for (col, &s) in g.iter().zip(of) {
                if let Some(p) = palettes.get_mut(s) {
                    p.push(ink[col.segs[0]].fill);
                }
            }
        }
    }
    let keyed = |c: usize| -> Option<Vec<Fill>> {
        let palette = palettes.get(c)?;
        (palette.len() >= 2 && distinct(palette)).then(|| palette.clone())
    };
    // The chart's own bars and the labels its cells hold, sorted once a reading (review), where
    // sorting them for each series was quadratic in a chart's bars.
    let mut mine: Vec<usize> = groups
        .iter()
        .flatten()
        .flat_map(|c| c.segs.iter().copied())
        .collect();
    mine.sort_unstable();
    let mut sorted = used.clone();
    sorted.sort_unstable();
    let held = Held {
        own: &sorted,
        taken,
    };
    let name = |f: Fill, reach: &mut Reach| {
        legend(
            f,
            &mine,
            labels,
            ink,
            dots,
            (bars, near),
            boxes,
            held,
            reach,
        )
    };
    let mut headers: Vec<Vec<usize>> = series
        .iter()
        .enumerate()
        .map(|(c, &f)| match keyed(c) {
            Some(palette) => {
                let names: Vec<usize> =
                    palette.into_iter().filter_map(|f| name(f, reach)).collect();
                if reach.chains.alike(names.iter().copied(), labels, ink) {
                    names.into_iter().take(1).collect()
                } else {
                    Vec::new()
                }
            }
            None => name(f, reach).into_iter().collect(),
        })
        .collect();
    // Decision #92: a series no legend names takes the lines set beside its bar, the first
    // column's at its left or the last's at its right — none another series' name holds.
    if axis == Axis::Vertical {
        // The labels the cells and names hold, gathered once and grown as a name is read (review),
        // where gathering them for each series was quadratic in a chart's bars.
        let mut held: HashSet<usize> = used
            .iter()
            .chain(headers.iter().flatten())
            .copied()
            .collect();
        for (c, &f) in series.iter().enumerate() {
            if headers[c].is_empty() {
                headers[c] = beside(f, chart, labels, ink, (&held, taken), reach);
                held.extend(&headers[c]);
            }
        }
    }
    // A series with no number printed in it is no column.
    let mut printed = vec![false; series.len()];
    for (_, v) in &rows {
        for c in v {
            printed[c.0] = true;
        }
    }
    let keep: Vec<usize> = (0..series.len()).filter(|&c| printed[c]).collect();
    // A chart coloured by category takes no title: its colours key its categories, and the line
    // above it is as often the section's heading (`-v2`). `-v3`: the one series that carries
    // numbers takes the title, whatever else is drawn beside it — a progress bar's track, a colour
    // that prints none.
    if let [only] = keep[..] {
        if headers[only].is_empty() && !chart.by_category {
            let top = rows
                .iter()
                .flat_map(|(_, v)| v.iter())
                .map(|&(_, k)| labels[k].y0)
                .fold(bars.y0, i64::min);
            headers[only].extend(title_near(
                labels,
                QuantRect { y0: top, ..bars },
                held,
                reach,
            ));
        }
    }
    Some(Found {
        headers: keep.iter().map(|&c| headers[c].clone()).collect(),
        rows: {
            // Each kept series' place among those kept: every series a number was printed in is.
            let mut place = vec![0; series.len()];
            for (i, &c) in keep.iter().enumerate() {
                place[c] = i;
            }
            rows.into_iter()
                .map(|(c, v)| (c, v.into_iter().map(|(col, k)| (place[col], k)).collect()))
                .collect()
        },
        panels: Vec::new(),
    })
}

/// The numbers segment `r` of column `c` could read, each with whether it is set on the segment:
/// one set on it, or one just past its end where it is the column's one segment.
///
/// **Only the numbers [`Reach`] finds near the segment are read** (review), where reading every
/// label for each segment, and its number each time, was quadratic in a page's bars.
fn picks(
    axis: Axis,
    r: QuantRect,
    c: &Column,
    labels: &[Label],
    reach: &mut Reach,
) -> Vec<(usize, bool)> {
    let on = |k: &Label| match axis {
        Axis::Vertical => {
            r.x0 - k.h / 4 <= k.cx()
                && k.cx() <= r.x1 + k.h / 4
                && r.y0 - 3 * k.h / 10 <= k.cy()
                && k.cy() <= r.y1 + 3 * k.h / 10
        }
        Axis::Horizontal => {
            r.y0 - k.h / 4 <= k.cy()
                && k.cy() <= r.y1 + k.h / 4
                && r.x0 - 3 * k.h / 10 <= k.cx()
                && k.cx() <= r.x1 + 3 * k.h / 10
        }
    };
    let beyond = |k: &Label| match axis {
        Axis::Vertical => {
            c.lo - k.h / 4 <= k.cx()
                && k.cx() <= c.hi + k.h / 4
                && k.y1 <= c.end + 3 * k.h / 10
                && 2 * (c.end - k.y1) <= 3 * k.h
        }
        Axis::Horizontal => {
            c.lo - k.h / 4 <= k.cy()
                && k.cy() <= c.hi + k.h / 4
                && k.x0 >= c.end - 3 * k.h / 10
                && k.x0 - c.end <= 3 * k.h
        }
    };
    let single = c.segs.len() == 1;
    let mut near = reach.on.touching(r);
    if single {
        let (i, end) = match axis {
            Axis::Vertical => (
                0,
                QuantRect {
                    x0: c.lo,
                    y0: c.end,
                    x1: c.hi,
                    y1: c.end,
                },
            ),
            Axis::Horizontal => (
                1,
                QuantRect {
                    x0: c.end,
                    y0: c.lo,
                    x1: c.end,
                    y1: c.hi,
                },
            ),
        };
        near.extend(reach.beyond[i].touching(end));
        near.sort_unstable();
        near.dedup();
    }
    near.into_iter()
        .map(|k| (k, on(&labels[k])))
        .filter(|&(k, on)| on || (single && beyond(&labels[k])))
        .collect()
}

/// The labels a group from `lo` to `hi` across the bars, standing on `base`, could read as its
/// category: below it on a vertical chart, left of it on a horizontal one, within a quarter of
/// the chart's `gap` between groups of its span.
///
/// **Only the labels [`Reach`] finds near the group's base are read** (review), where reading
/// every label for each group was quadratic in a page's bars.
fn at_base(
    axis: Axis,
    (lo, hi, base): (i64, i64, i64),
    gap: i64,
    labels: &[Label],
    reach: &mut Reach,
) -> Vec<usize> {
    let q = gap.div_euclid(4);
    let (i, near) = match axis {
        Axis::Vertical => (
            0,
            QuantRect {
                x0: lo - q,
                y0: base,
                x1: hi + q,
                y1: base,
            },
        ),
        Axis::Horizontal => (
            1,
            QuantRect {
                x0: base,
                y0: lo - q,
                x1: base,
                y1: hi + q,
            },
        ),
    };
    reach.category[i]
        .touching(near)
        .into_iter()
        .filter(|&k| {
            let l = &labels[k];
            match axis {
                Axis::Vertical => {
                    4 * (lo - l.cx()) <= gap
                        && 4 * (l.cx() - hi) <= gap
                        && l.y0 >= base - 3 * l.h / 10
                        && l.y0 - base <= 8 * l.h
                }
                Axis::Horizontal => {
                    4 * (lo - l.cy()) <= gap
                        && 4 * (l.cy() - hi) <= gap
                        && 10 * (l.x1 - base) <= 3 * l.h
                        && base - l.x1 <= 15 * l.h
                }
            }
        })
        .collect()
}

/// A page's labels, each as a box that touches what a chart's rules ask of it — a segment, a
/// single bar's end, a group's base, a swatch, the space between a legend and its chart, a name's
/// last line — wherever the rule reads the label there, and perhaps somewhat further, and its
/// bars: built once a page, so no label's number is read twice, and each asks only of the labels
/// or bars near it.
#[derive(Debug, Default)]
struct Reach {
    /// Where a number reads as set on a segment of either axis: its centre, give or take the
    /// larger of a quarter and 3/10 of its height each way.
    on: Near,
    /// Where it reads as just past a single bar's end, a vertical chart's and a horizontal one's:
    /// its centre across the bar give or take a quarter of its height, and its foot from 3/2 of
    /// its height above the end to 3/10 of it below, or its left edge from 3/10 of it left of the
    /// end to three times it right.
    beyond: [Near; 2],
    /// Every label, where it reads as the category of a group on a base, a vertical chart's and a
    /// horizontal one's: its centre, and its top from 3/10 of its height above the base to eight
    /// times it below, or its right edge from 15 times it left of the base to 3/10 of it right.
    category: [Near; 2],
    /// Every label, where it names the swatch beside it ([`legend`]): its left edge from twice its
    /// height right of the swatch's right edge to on it, and its centre give or take 3/5 of its
    /// height.
    named: Near,
    /// Every label, where it stands between a legend and its chart ([`between`]): its width, at
    /// its middle's height.
    level: Near,
    /// The names a legend reads, line by line ([`Chains`]).
    chains: Chains,
    /// Every rectangle that can be a bar, where a label lies on it ([`on_ink`]).
    ink: Near,
    /// Every such rectangle, then every dot, at its middle, where it is an entry a name runs into
    /// ([`runs_into`]).
    marks: Near,
    /// Whether each label reads as a number.
    number: Vec<bool>,
    /// Every label, where it is a chart's title over it ([`title_near`]): its width, and its foot
    /// to four of its heights below.
    over: Near,
    /// Every label, where it stands on a title's line ([`title_near`]): its width, at its baseline.
    bases: Near,
    /// Every label, where it is a panel title's line over the one below ([`panel_title`]): its
    /// width, and from its middle down to its foot and 3/5 of its height past it — the two ends a
    /// line below must stand under.
    stacked: Near,
    /// Every small square bar, then every dot, in a known colour: what a legend may key a series
    /// with ([`legend`]). By its colour's components in steps of `NEAR_COLOUR + 1` thousandths, so
    /// a colour near another's stands in its step or one beside, then in order.
    squares: Vec<((u8, [i32; 4]), usize)>,
    /// Where each step's squares stand among them.
    steps: HashMap<(u8, [i32; 4]), (usize, usize)>,
    /// The squares of a step that name a label, at their middles, once a legend asks for the step:
    /// each named then, once (review), where naming each for every series was quadratic in a
    /// page's bars where a chart stands among many entries, and only the steps a legend asks for,
    /// where naming every square of the page cost a page of many small boxes and no legend.
    swatch: HashMap<(u8, [i32; 4]), Near>,
    /// Each such swatch's name: the one label beside it, no number but a year, its line running
    /// into no other entry.
    entry: HashMap<usize, usize>,
    /// Every rectangle that can be a bar in a known colour, by its colour, then in order.
    colours: Vec<usize>,
    /// Those of a colour, as boxes, once a legend asks for the colour ([`legend`]'s bars nearer a
    /// swatch): only the colours a legend reads (review), where one held for every colour cost a
    /// page of many colours memory for each.
    painted: HashMap<Fill, Near>,
    /// Every chart's box, by each of its known colours ([`legend`]'s charts nearer a swatch).
    charted: HashMap<Fill, Near>,
}

impl Reach {
    fn of(labels: &[Label], ink: &[Bar], dots: &[Bar], boxes: &[(QuantRect, Fill)]) -> Self {
        let mut reach = Reach::default();
        for (i, b) in ink.iter().enumerate() {
            reach.ink.push(i, b.rect);
            let y = (b.rect.y0 + b.rect.y1).div_euclid(2);
            let end = QuantRect {
                x0: b.rect.x1,
                y0: y,
                x1: b.rect.x1,
                y1: y,
            };
            reach.chains.before.push(i, end);
        }
        for (i, &(b, f)) in boxes.iter().enumerate() {
            if f.count != 0 {
                reach.charted.entry(f).or_default().push(i, b);
            }
        }
        for (i, b) in ink.iter().chain(dots).enumerate() {
            let (x, y) = (
                (b.rect.x0 + b.rect.x1).div_euclid(2),
                (b.rect.y0 + b.rect.y1).div_euclid(2),
            );
            let middle = QuantRect {
                x0: x,
                y0: y,
                x1: x,
                y1: y,
            };
            reach.marks.push(i, middle);
        }
        for (k, l) in labels.iter().enumerate() {
            let (cx, cy, h) = (l.cx(), l.cy(), l.h);
            let below = QuantRect {
                x0: cx,
                y0: l.y0 - 8 * h,
                x1: cx,
                y1: l.y0 + 3 * h / 10,
            };
            let left = QuantRect {
                x0: l.x1 - (3 * h).div_euclid(10),
                y0: cy,
                x1: l.x1 + 15 * h,
                y1: cy,
            };
            let named = QuantRect {
                x0: l.x0 - 2 * h,
                y0: cy - (3 * h).div_euclid(5),
                x1: l.x0,
                y1: cy + (3 * h).div_euclid(5),
            };
            let level = QuantRect {
                x0: l.x0,
                y0: cy,
                x1: l.x1,
                y1: cy,
            };
            let wraps = QuantRect {
                x0: l.x0 - h.div_euclid(2),
                y0: l.y0 - (3 * h).div_euclid(5),
                x1: l.x0 + h.div_euclid(2),
                y1: l.y0 + (3 * h).div_euclid(10),
            };
            reach.category[0].push(k, below);
            reach.category[1].push(k, left);
            reach.named.push(k, named);
            let over = QuantRect {
                x0: l.x0,
                y0: l.y1,
                x1: l.x1,
                y1: l.y1 + 4 * h,
            };
            let base = QuantRect {
                x0: l.x0,
                y0: l.base,
                x1: l.x1,
                y1: l.base,
            };
            reach.level.push(k, level);
            reach.chains.wraps.push(k, wraps);
            let stacked = QuantRect {
                x0: l.x0,
                y0: cy,
                x1: l.x1,
                y1: l.y1 + (3 * h).div_euclid(5),
            };
            reach.over.push(k, over);
            reach.bases.push(k, base);
            reach.stacked.push(k, stacked);
            reach.number.push(number(&l.text).is_some());
            if !reach.number[k] {
                continue;
            }
            let m = (h / 4).max(3 * h / 10);
            let on = QuantRect {
                x0: cx - m,
                y0: cy - m,
                x1: cx + m,
                y1: cy + m,
            };
            let up = QuantRect {
                x0: cx - h / 4,
                y0: l.y1 - 3 * h / 10,
                x1: cx + h / 4,
                y1: l.y1 + (3 * h).div_euclid(2),
            };
            let right = QuantRect {
                x0: l.x0 - 3 * h,
                y0: cy - h / 4,
                x1: l.x0 + 3 * h / 10,
                y1: cy + h / 4,
            };
            reach.on.push(k, on);
            reach.beyond[0].push(k, up);
            reach.beyond[1].push(k, right);
        }
        let small = |b: &Bar| b.rect.x1 - b.rect.x0 <= 2500 && b.rect.y1 - b.rect.y0 <= 2500;
        let squares = ink
            .iter()
            .enumerate()
            .filter(|(_, b)| small(b) && !b.rounded);
        let dotted = dots.iter().enumerate().map(|(j, b)| (ink.len() + j, b));
        reach.squares = squares
            .chain(dotted)
            .filter(|(_, b)| b.fill.count != 0)
            .map(|(i, b)| (Reach::step(b.fill), i))
            .collect();
        reach.squares.sort_unstable();
        let mut from = 0;
        for (to, &(key, _)) in reach.squares.iter().enumerate() {
            if reach.squares[from].0 != key {
                reach.steps.insert(reach.squares[from].0, (from, to));
                from = to;
            }
        }
        if let Some(&(key, _)) = reach.squares.last() {
            reach.steps.insert(key, (from, reach.squares.len()));
        }
        reach.chains.most = KEPT * labels.len();
        reach.chains.most_text = KEPT * labels.iter().map(|l| l.text.len() + 1).sum::<usize>();
        reach.colours = (0..ink.len()).filter(|&i| ink[i].fill.count != 0).collect();
        reach.colours.sort_by_key(|&i| (ink[i].fill, i));
        reach
    }
}

/// Labels or bars as boxes, asked for those whose box touches a rectangle.
#[derive(Debug, Default)]
struct Near {
    /// Each box's label or bar, in the order added.
    labels: Vec<usize>,
    boxes: crate::latest::Latest,
}

impl Near {
    /// Adds label or bar `k`'s box `b`.
    fn push(&mut self, k: usize, b: QuantRect) {
        self.labels.push(k);
        self.boxes.push(Self::point(b));
    }

    /// Box `b` as [`crate::latest::Latest`] holds it, `[x0, -x1, y0, -y1]`. `as` rounds an
    /// integer to the nearest `f64` and never past a larger one, so a box touching another in
    /// integers touches it so held, and one that only touches it rounded is read too.
    #[allow(clippy::cast_precision_loss)]
    fn point(b: QuantRect) -> [f64; 4] {
        [b.x0 as f64, -(b.x1 as f64), b.y0 as f64, -(b.y1 as f64)]
    }

    /// Whether `found` holds for a label or bar whose box touches `r`, edges included, or only
    /// rounding joins: it is given such labels or bars, in no order, until it holds for one.
    #[allow(clippy::cast_precision_loss)]
    fn any_touching(&mut self, r: QuantRect, mut found: impl FnMut(usize) -> bool) -> bool {
        let bound = [r.x1 as f64, -(r.x0 as f64), r.y1 as f64, -(r.y0 as f64)];
        let Near { labels, boxes } = self;
        boxes.any_at_most(bound, |j| found(labels[j]))
    }

    /// The labels or bars, in order, whose boxes touch `r`, edges included — and any only
    /// rounding joins.
    fn touching(&mut self, r: QuantRect) -> Vec<usize> {
        let mut out = Vec::new();
        self.any_touching(r, |k| {
            out.push(k);
            false
        });
        out.sort_unstable();
        out
    }
}

/// Left edges, from `lo` to `hi`, both included.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Edges {
    lo: i64,
    hi: i64,
}

impl Edges {
    /// Every left edge.
    const ALL: Edges = Edges {
        lo: i64::MIN,
        hi: i64::MAX,
    };

    /// The left edges of the names `l` may be a line of: its own give or take half its height.
    fn of(l: &Label) -> Edges {
        Edges {
            lo: l.x0 - l.h.div_euclid(2),
            hi: l.x0 + l.h.div_euclid(2),
        }
    }

    fn has(self, x0: i64) -> bool {
        self.lo <= x0 && x0 <= self.hi
    }

    /// The edges in both.
    fn and(self, other: Edges) -> Edges {
        Edges {
            lo: self.lo.max(other.lo),
            hi: self.hi.min(other.hi),
        }
    }
}

/// Answers about a line or a step from it, each kept with the left edges it holds under: by what
/// was asked and the least of the edges, the greatest of them and the answer.
#[derive(Debug)]
struct Spans<K, V>(BTreeMap<(K, i64), (i64, V)>);

impl<K, V> Default for Spans<K, V> {
    fn default() -> Self {
        Spans(BTreeMap::new())
    }
}

impl<K: Copy + Ord, V> Spans<K, V> {
    /// The answer to `k` under the left edge `x0`, if kept, and the edges it was kept with.
    fn get(&self, k: K, x0: i64) -> Option<(&V, Edges)> {
        let (&(at, lo), (hi, v)) = self.0.range(..=(k, x0)).next_back()?;
        (at == k && x0 <= *hi).then_some((v, Edges { lo, hi: *hi }))
    }

    /// Keeps the answer `v` to `k` under `edges`, dropping every other once there are `most`: an
    /// answer dropped is read again.
    fn keep(&mut self, k: K, (v, edges): (V, Edges), most: usize) {
        if self.0.len() >= most {
            self.0.clear();
        }
        self.0.insert((k, edges.lo), (edges.hi, v));
    }
}

/// A legend's names, each a line and the lines it wraps onto: the same left edge, under a line
/// apart, no swatch before them. **Each line's next is read once** under a left edge, and a name's
/// text and lines are asked of those (review), where reading a name's lines again for each swatch
/// near it, and every bar for each line, took time in the cube of a column of names.
///
/// **What is read is kept with every left edge it holds under** ([`Edges`]; review), where a line
/// read on, and kept, for each name's own edge took time and memory in the names of a column
/// times their edges.
#[derive(Debug, Default)]
struct Chains {
    /// Every label, where it is the next line of a name: its left edge give or take half its
    /// height, and its top from 3/5 of its height below the line's foot to 3/10 of it above.
    wraps: Near,
    /// Every rectangle that can be a bar, at its right edge and its middle's height: one just left
    /// of a line, level with it, is the swatch of another name.
    before: Near,
    /// Each line's line `2^j` lines on, by the line and `j`, once asked; `None` past a last line.
    steps: Spans<(usize, u32), Option<usize>>,
    /// The name each line begins, to its last line: a node of `text`.
    names: Spans<usize, usize>,
    /// The names' text read backward, from the last character, as a trie whose root is 0: two
    /// names read alike where they end at one node.
    text: HashMap<(usize, char), usize>,
    /// How many answers `steps` and `names` each keep: [`KEPT`] for each label.
    most: usize,
    /// How long `text` may be before names are read anew: [`KEPT`] for each of the labels'
    /// characters.
    most_text: usize,
}

/// How many steps are kept for each label: more than the doublings of any page's labels, so the
/// steps from every line of one column are all kept.
const KEPT: usize = 32;

/// How many labels are read around a line's next for the left edges it is next under: over a row
/// of small labels with a name's edge in each gap, reading the row for each grew with its square.
const AROUND: usize = 64;

impl Chains {
    /// The line after `prev` in a name whose first line's left edge is `x0`: the one label at that
    /// edge give or take half its height, its top from 3/10 of its height above `prev`'s foot to
    /// 3/5 of it below and below `prev`'s top, with no bar just left of it level with its middle.
    /// `None` where none or more than one stands there. With it, left edges from `x0` each way
    /// under which the same is so: as far as the labels that stand there do under each, and up to
    /// the first under which another does, or `x0` alone past [`AROUND`] labels around.
    ///
    /// Each line's top lies below the last's, so a name never reads a line twice.
    fn next(
        &mut self,
        prev: usize,
        x0: i64,
        labels: &[Label],
        ink: &[Bar],
    ) -> (Option<usize>, Edges) {
        let p = &labels[prev];
        let Chains { wraps, before, .. } = self;
        let under = |edges: Edges| QuantRect {
            x0: edges.lo,
            y0: p.y1,
            x1: edges.hi,
            y1: p.y1,
        };
        let mut follows = |l: &Label| {
            -3 * l.h <= 10 * (l.y0 - p.y1)
                && 5 * (l.y0 - p.y1) <= 3 * l.h
                && l.y0 > p.y0
                && !Self::swatch_before(l, ink, before)
        };
        let (mut next, mut edges) = (None, Edges::of(p));
        if wraps.any_touching(under(Edges { lo: x0, hi: x0 }), |k| {
            let of = Edges::of(&labels[k]);
            if !of.has(x0) || !follows(&labels[k]) {
                return false;
            }
            let second = next.is_some();
            edges = if second { edges.and(of) } else { of };
            next = Some(k);
            second
        }) {
            return (None, edges); // both stand there under these
        }
        // Up to the nearest edge under which another stands there, each way.
        let (around, mut left) = (edges, AROUND);
        if wraps.any_touching(under(around), |k| {
            if left == 0 {
                return true;
            }
            left -= 1;
            let of = Edges::of(&labels[k]);
            if Some(k) != next && follows(&labels[k]) {
                if of.lo > x0 {
                    edges.hi = edges.hi.min(of.lo - 1);
                } else {
                    edges.lo = edges.lo.max(of.hi + 1);
                }
            }
            false
        }) {
            edges = Edges { lo: x0, hi: x0 };
        }
        (next, edges)
    }

    /// The line `2^j` lines after `u` in a name whose left edge is `x0`, and left edges under
    /// which the lines read on to it, or to the name's last, are the same.
    fn step(
        &mut self,
        u: usize,
        x0: i64,
        j: u32,
        labels: &[Label],
        ink: &[Bar],
    ) -> (Option<usize>, Edges) {
        if let Some((&to, edges)) = self.steps.get((u, j), x0) {
            return (to, edges);
        }
        let read = if j == 0 {
            self.next(u, x0, labels, ink)
        } else {
            match self.step(u, x0, j - 1, labels, ink) {
                (Some(w), edges) => {
                    let (to, rest) = self.step(w, x0, j - 1, labels, ink);
                    (to, edges.and(rest))
                }
                none => none,
            }
        };
        self.steps.keep((u, j), read, self.most);
        read
    }

    /// The last line whose top is not below `top` in the name whose left edge is `x0`, from its
    /// line `from` on, and left edges under which the lines read on to it are the same: `2^j`
    /// lines at a time, each step twice the last while it lands there, then each half.
    fn last(
        &mut self,
        from: usize,
        x0: i64,
        top: i64,
        labels: &[Label],
        ink: &[Bar],
    ) -> (usize, Edges) {
        let (mut at, mut edges) = (from, Edges::ALL);
        let mut on = |j: u32| match self.step(at, x0, j, labels, ink) {
            (Some(w), of) if labels[w].y0 <= top => {
                (at, edges) = (w, edges.and(of));
                true
            }
            _ => false,
        };
        let mut j = 0;
        while on(j) {
            j += 1;
        }
        // That line is fewer than `2^j` lines on.
        for j in (0..j).rev() {
            on(j);
        }
        (at, edges)
    }

    /// Whether a bar ends just left of `l`, from on its left edge to twice its height left of it,
    /// its middle level with `l`'s give or take 3/5 of `l`'s height. Only the bars ending there
    /// are read: an integer within 3/5 of the height is within its floor.
    fn swatch_before(l: &Label, ink: &[Bar], before: &mut Near) -> bool {
        let q = (3 * l.h).div_euclid(5);
        let near = QuantRect {
            x0: l.x0 - 2 * l.h,
            y0: l.cy() - q,
            x1: l.x0,
            y1: l.cy() + q,
        };
        before.any_touching(near, |i| {
            let b = &ink[i];
            5 * ((b.rect.y0 + b.rect.y1).div_euclid(2) - l.cy()).abs() <= 3 * l.h
                && 0 <= l.x0 - b.rect.x1
                && l.x0 - b.rect.x1 <= 2 * l.h
        })
    }

    /// Whether `o` is a line of the name whose first line is `first`. Each line's top lies below
    /// the last's, so it is where it is the last whose top is not below its own. A label whose
    /// left edge is too far from the name's for any line is none of its lines with nothing read,
    /// and no label has its own lines read (review).
    fn holds(&mut self, first: usize, o: usize, labels: &[Label], ink: &[Bar]) -> bool {
        let x0 = labels[first].x0;
        o == first
            || (Edges::of(&labels[o]).has(x0)
                && self.last(first, x0, labels[o].y0, labels, ink).0 == o)
    }

    /// Whether the names whose first lines are `firsts` read alike, read up to the first that does
    /// not. Names alike are read into the same `text`, so it grows by no more than two names', and
    /// is begun again once it is long (review), where a page's names by many ways each kept theirs.
    fn alike(
        &mut self,
        firsts: impl Iterator<Item = usize>,
        labels: &[Label],
        ink: &[Bar],
    ) -> bool {
        if self.text.len() > self.most_text {
            self.text.clear();
            self.names = Spans::default();
        }
        let mut names = firsts.map(|k| self.name(k, labels, ink));
        let first = names.next();
        names.all(|name| Some(name) == first)
    }

    /// The name whose first line is `first`, its lines' text joined by spaces, as a node of
    /// `text`: each line not yet named is named from the line after it, last first.
    fn name(&mut self, first: usize, labels: &[Label], ink: &[Bar]) -> usize {
        let x0 = labels[first].x0;
        let mut unnamed = Vec::new();
        let mut at = Some(first);
        // What the lines from the last one unnamed on are named, and the edges they are under.
        let (mut rest, mut edges) = (None, Edges::ALL);
        while let Some(k) = at {
            if let Some((&node, of)) = self.names.get(k, x0) {
                (rest, edges) = (Some(node), of);
                break;
            }
            let (next, of) = self.step(k, x0, 0, labels, ink);
            unnamed.push((k, of));
            at = next;
        }
        for &(k, of) in unnamed.iter().rev() {
            let mut node = rest.map_or(0, |n| self.read(n, ' '));
            for c in labels[k].text.chars().rev() {
                node = self.read(node, c);
            }
            edges = edges.and(of);
            self.names.keep(k, (node, edges), self.most);
            rest = Some(node);
        }
        rest.expect("the first line is named")
    }

    /// The trie node one character `c` on from `node`.
    fn read(&mut self, node: usize, c: char) -> usize {
        let fresh = self.text.len() + 1;
        *self.text.entry((node, c)).or_insert(fresh)
    }
}

impl Reach {
    /// A colour's step: its count, and each component in steps of `NEAR_COLOUR + 1`.
    fn step(f: Fill) -> (u8, [i32; 4]) {
        (f.count, f.components.map(|c| c.div_euclid(NEAR_COLOUR + 1)))
    }

    /// The steps a colour [`Fill::near`] `fill` may stand in: its own or one beside it, each way.
    fn steps(fill: Fill) -> impl Iterator<Item = (u8, [i32; 4])> {
        let (count, at) = Reach::step(fill);
        (0..81).map(move |n| {
            let mut key = at;
            let mut m = n;
            for k in &mut key {
                *k += m % 3 - 1;
                m /= 3;
            }
            (count, key)
        })
    }

    /// The swatches ([`Reach::swatch`]) whose middle lies in `r`, in a colour [`Fill::near`]
    /// `fill` may be.
    fn swatches(
        &mut self,
        fill: Fill,
        r: QuantRect,
        (labels, ink, dots): (&[Label], &[Bar], &[Bar]),
    ) -> Vec<usize> {
        let mut out = Vec::new();
        if fill.count == 0 {
            return out;
        }
        for key in Reach::steps(fill) {
            let Some(&(from, to)) = self.steps.get(&key) else {
                continue;
            };
            if !self.swatch.contains_key(&key) {
                let mut near = Near::default();
                for j in from..to {
                    let i = self.squares[j].1;
                    let b = ink.get(i).unwrap_or_else(|| &dots[i - ink.len()]);
                    if let Some(k) = self.name(b, labels, ink, dots) {
                        let (x, y) = (
                            (b.rect.x0 + b.rect.x1).div_euclid(2),
                            (b.rect.y0 + b.rect.y1).div_euclid(2),
                        );
                        let middle = QuantRect {
                            x0: x,
                            y0: y,
                            x1: x,
                            y1: y,
                        };
                        near.push(i, middle);
                        self.entry.insert(i, k);
                    }
                }
                self.swatch.insert(key, near);
            }
            out.extend(self.swatch.get_mut(&key).expect("asked").touching(r));
        }
        out
    }

    /// Square `b`'s name ([`Reach::entry`]), if it names one.
    fn name(&mut self, b: &Bar, labels: &[Label], ink: &[Bar], dots: &[Bar]) -> Option<usize> {
        let names = beside_swatch(b.rect, labels, self);
        let [k] = names[..] else { return None };
        let l = &labels[k];
        // No number but a year; nor a name running into the next entry: its square, or its dot.
        ((number(&l.text).is_none() || is_year(&l.text)) && !runs_into(l, b, ink, dots, self))
            .then_some(k)
    }

    /// The bars of colour `fill` ([`Reach::painted`]), filed once.
    fn painted(&mut self, fill: Fill, ink: &[Bar]) -> &mut Near {
        let colours = &self.colours;
        self.painted.entry(fill).or_insert_with(|| {
            let from = colours.partition_point(|&i| ink[i].fill < fill);
            let to = from + colours[from..].partition_point(|&i| ink[i].fill == fill);
            let mut near = Near::default();
            for &i in &colours[from..to] {
                near.push(i, ink[i].rect);
            }
            near
        })
    }
}

/// The cells a chart's segments read, from each segment's cell, the numbers it could read — each
/// with whether it is set on the segment or just past a single bar's end — and its length: a
/// segment reads its one number.
///
/// Decision #104: with `aside`, a segment that could read two numbers or more first sets aside each
/// that just one other segment reads alone, and reads the one left. Thin bars set side by side
/// each print their number past their own end, and where the second is the longer its number lies
/// just past the first's end as well: the first could read both, the second only its own.
///
/// Decision #107: with `prefer`, a segment left two numbers — one set on it, one just past its end
/// — reads the one set on it (`Some(true)`) or the one past its end (`Some(false)`). Three left, or
/// two both on it or both past its end, it reads neither.
fn seated(
    segments: Vec<Segment>,
    aside: bool,
    prefer: Option<bool>,
) -> Vec<((usize, usize), usize, i64)> {
    // How many segments read each number alone, counted once (review), where counting them for
    // each number a segment could read was quadratic in a chart's bars.
    let mut alone: HashMap<usize, usize> = HashMap::new();
    for (_, picks, _) in &segments {
        if let [(k, _)] = picks[..] {
            *alone.entry(k).or_default() += 1;
        }
    }
    segments
        .into_iter()
        .filter_map(|(cell, picks, length)| {
            let left: Vec<(usize, bool)> = if aside && picks.len() > 1 {
                picks
                    .into_iter()
                    .filter(|(k, _)| alone.get(k).copied().unwrap_or(0) != 1)
                    .collect()
            } else {
                picks
            };
            let preferred: Vec<usize> = match left[..] {
                [a, b] => [a, b]
                    .into_iter()
                    .filter(|p| prefer == Some(p.1))
                    .map(|p| p.0)
                    .collect(),
                _ => Vec::new(),
            };
            match (&left[..], &preferred[..]) {
                ([(k, _)], _) | (_, [k]) => Some((cell, *k, length)),
                _ => None,
            }
        })
        .collect()
}

/// Small multiples (decision #91): horizontal charts set side by side, each right of the last,
/// that read no categories of their own while their groups stand at the heights of the first's
/// rows, are panels of one chart — one table, a row per category, each panel's columns under its
/// title, the panels read left to right while each reads. Each printed label sits in one cell, so
/// a legend names the first panel's series only.
///
/// `boxes_of` are the charts' [`bars_box`]es. **The nearest chart right of a panel is looked up**
/// (review), where reading every chart's bars for each panel was quadratic in a page's charts and
/// bars.
fn small_multiples(
    (charts, boxes_of): (&[Chart], &[QuantRect]),
    read: &mut [Option<Found>],
    labels: &[Label],
    reach: &mut Reach,
    ink: &[Bar],
    dots: &[Bar],
    boxes: &[(QuantRect, Fill)],
) {
    let mut right = RightOf::of(boxes_of, |p| charts[p].axis == Axis::Horizontal);
    for q in 0..charts.len() {
        let Some(first) = &read[q] else { continue };
        if charts[q].axis != Axis::Horizontal {
            continue;
        }
        let categories: Vec<Vec<usize>> = first.rows.iter().map(|r| r.0.clone()).collect();
        let heights = Heights::of(&categories, labels);
        let mut panels = vec![q];
        loop {
            let last = boxes_of[*panels.last().expect("a panel")];
            // The nearest chart to its right, level with it: a panel where it read nothing of its
            // own and its groups stand at the categories' heights.
            match right.next(last) {
                Some(p) if read[p].is_none() && aligned(&charts[p], &categories, &heights) => {
                    panels.push(p);
                }
                _ => break,
            }
        }
        if panels.len() < MIN_BARS {
            continue;
        }
        let rects: Vec<QuantRect> = panels.iter().map(|&p| boxes_of[p]).collect();
        // Its categories and numbers are no title; its header may be, read again below.
        let mut held: Vec<usize> = first
            .rows
            .iter()
            .flat_map(|(c, v)| c.iter().copied().chain(v.iter().map(|v| v.1)))
            .collect();
        held.sort_unstable();
        let mut across = across(&rects);
        let titles: Vec<Vec<usize>> = (0..panels.len())
            .map(|i| panel_title(labels, (&rects, &mut across), i, &held, reach))
            .collect();
        if titles.iter().any(Vec::is_empty) {
            continue;
        }
        let mut taken: Vec<usize> = titles.iter().flatten().copied().collect();
        taken.sort_unstable();
        let around = taken.iter().map(|&k| labels[k].rect()).reduce(union);
        let taken = (taken.as_slice(), around);
        // Read again, the titles taken: a title set between a legend and its panel hid it.
        let Some(first) = table(&charts[q], labels, reach, ink, dots, boxes, &[], taken) else {
            continue;
        };
        let mut merged = Found {
            panels: vec![(titles[0].clone(), first.headers.len())],
            headers: first.headers,
            rows: first.rows,
        };
        // The labels naming its series so far, grown as a panel's are added (review), where
        // gathering them for each panel was quadratic in a row's panels.
        let mut named: HashSet<usize> = merged.headers.iter().flatten().copied().collect();
        // Panels read left to right, while each reads.
        for (i, &p) in panels.iter().enumerate().skip(1) {
            let Some(f) = table(
                &charts[p],
                labels,
                reach,
                ink,
                dots,
                boxes,
                &categories,
                taken,
            ) else {
                break;
            };
            // A label naming an earlier panel's series names no other: a printed label sits in one
            // cell, and the shared categories bring the legend as near every panel.
            let offset = merged.headers.len();
            merged.headers.extend(f.headers.iter().map(|h| {
                if h.iter().any(|k| named.contains(k)) {
                    Vec::new()
                } else {
                    h.clone()
                }
            }));
            named.extend(merged.headers[offset..].iter().flatten());
            // Each category's first row, looked up (review), where reading every row for each was
            // quadratic in a chart's bars.
            let mut row_of: HashMap<&[usize], usize> = HashMap::new();
            for (i, r) in f.rows.iter().enumerate() {
                row_of.entry(r.0.as_slice()).or_insert(i);
            }
            for row in &mut merged.rows {
                if let Some(&i) = row_of.get(row.0.as_slice()) {
                    row.1
                        .extend(f.rows[i].1.iter().map(|&(c, k)| (offset + c, k)));
                }
            }
            merged.panels.push((titles[i].clone(), f.headers.len()));
        }
        // Panels of one column each need no second header row: each title names its column.
        if merged.panels.iter().all(|p| p.1 == 1) {
            merged.headers = merged.panels.drain(..).map(|p| p.0).collect();
        }
        read[q] = Some(merged);
    }
}

/// The charts a panel can be followed by, to find the nearest right of one, level with it
/// ([`small_multiples`]).
struct RightOf {
    /// The charts, from the rightmost.
    order: Vec<usize>,
    /// Each chart's box, `[-x0, y0, -y1, 0]`, the newest the leftmost.
    right: Latest,
}

impl RightOf {
    /// The charts `boxes` holds that `kept` keeps: from the rightmost, so the newest standing right
    /// of a panel and across its height is the nearest. A box's edges are quantized, 2^53 at most
    /// each way, and exact as `f64`s, as are the bounds a quantum past them.
    fn of(boxes: &[QuantRect], kept: impl Fn(usize) -> bool) -> Self {
        let mut order: Vec<usize> = (0..boxes.len()).filter(|&p| kept(p)).collect();
        order.sort_by_key(|&p| std::cmp::Reverse((boxes[p].x0, p)));
        let mut right = Latest::default();
        #[allow(clippy::cast_precision_loss)]
        for &p in &order {
            let b = boxes[p];
            right.push([-(b.x0 as f64), b.y0 as f64, -(b.y1 as f64), 0.0]);
        }
        RightOf { order, right }
    }

    /// The chart whose box stands right of `last` and across its height, the leftmost, the first
    /// of those as far left.
    #[allow(clippy::cast_precision_loss)]
    fn next(&mut self, last: QuantRect) -> Option<usize> {
        self.right
            .last_at_most([
                -((last.x1 + 1) as f64),
                (last.y1 - 1) as f64,
                -((last.y0 + 1) as f64),
                0.0,
            ])
            .map(|place| self.order[place])
    }
}

/// Whether a chart's groups stand at the heights of a panel's categories: two or more, and eight
/// in ten of its groups, each at the height of one, give or take a quarter of the gap between
/// groups — a group missing a bar is narrower than its row.
fn aligned(chart: &Chart, categories: &[Vec<usize>], heights: &Heights) -> bool {
    let pad = gap(chart) / 4;
    let at = chart
        .groups
        .iter()
        .filter(|g| {
            heights
                .at(categories, (g[0].lo - pad, g[g.len() - 1].hi + pad))
                .is_some()
        })
        .count();
    at >= MIN_BARS && 10 * at >= 8 * chart.groups.len()
}

/// The gap between a chart's groups: the median, or a bar's thickness where it has one group.
fn gap(chart: &Chart) -> i64 {
    let groups = &chart.groups;
    let mut gaps: Vec<i64> = groups
        .windows(2)
        .map(|w| w[1][0].lo - w[0][w[0].len() - 1].hi)
        .collect();
    gaps.sort_unstable();
    gaps.get(gaps.len() / 2)
        .copied()
        .unwrap_or_else(|| groups[0][0].thickness())
}

/// A panel's categories by the middle of their lines, sorted (review): where reading every category
/// for each group was quadratic in a chart's bars.
struct Heights(Vec<(i64, usize)>);

impl Heights {
    fn of(categories: &[Vec<usize>], labels: &[Label]) -> Self {
        let mut at: Vec<(i64, usize)> = categories
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let y0 = c.iter().map(|&k| labels[k].y0).min().unwrap_or(0);
                let y1 = c.iter().map(|&k| labels[k].y1).max().unwrap_or(0);
                ((y0 + y1).div_euclid(2), i)
            })
            .collect();
        at.sort_unstable();
        Heights(at)
    }

    /// The one category whose lines' middle stands between `lo` and `hi`.
    fn at<'a>(&self, categories: &'a [Vec<usize>], (lo, hi): (i64, i64)) -> Option<&'a Vec<usize>> {
        let from = self.0.partition_point(|&(m, _)| m < lo);
        let to = self.0.partition_point(|&(m, _)| m <= hi);
        (to > from && to - from == 1).then(|| &categories[self.0[from].1])
    }
}

/// A panel's title (decision #91): the lines just over its bars, each over this panel and no
/// other, none a number but a year — the nearest within four lines of its top, the rest each set
/// just over the one below.
///
/// **Only the labels [`Reach`] finds over the panel, and over each line, are read, and only the
/// panels a label stands over** (review), where reading every label for each panel and each line,
/// and every panel for each label, was quadratic in a page's labels and charts. `across` holds the
/// panels' boxes ([`across`]); `held`, sorted, the labels the first panel's cells hold.
fn panel_title(
    labels: &[Label],
    (rects, across): (&[QuantRect], &mut Latest),
    i: usize,
    held: &[usize],
    reach: &mut Reach,
) -> Vec<usize> {
    let b = rects[i];
    let over = |l: &Label, r: &QuantRect| l.x0 < r.x1 && r.x0 < l.x1;
    // Exact as `f64`s: a label's edges are quantized, 2^53 at most each way.
    #[allow(clippy::cast_precision_loss)]
    let mut ok = |k: usize| {
        let l = &labels[k];
        held.binary_search(&k).is_err()
            && over(l, &b)
            && !across.any_at_most([(l.x1 - 1) as f64, -((l.x0 + 1) as f64), 0.0, 0.0], |j| {
                j != i
            })
            && (number(&l.text).is_none() || is_year(&l.text))
    };
    let Some(first) = reach
        .over
        .touching(QuantRect { y1: b.y0, ..b })
        .into_iter()
        .filter(|&k| ok(k) && labels[k].y1 <= b.y0 && b.y0 - labels[k].y1 <= 4 * labels[k].h)
        .max_by_key(|&k| (labels[k].y1, k))
    else {
        return Vec::new();
    };
    let mut block = vec![first];
    loop {
        let top = &labels[*block.last().expect("a line")];
        let next = reach
            .stacked
            .touching(QuantRect {
                x0: b.x0,
                y0: top.y0,
                x1: b.x1,
                y1: top.cy() - 1,
            })
            .into_iter()
            .filter(|&k| {
                ok(k)
                    && !block.contains(&k)
                    && labels[k].cy() < top.cy()
                    && 5 * (top.y0 - labels[k].y1) <= 3 * labels[k].h
            })
            .max_by_key(|&k| (labels[k].y1, k));
        match next {
            Some(k) => block.push(k),
            None => break,
        }
    }
    block.reverse();
    block
}

/// Panels' boxes as [`Latest`] holds them for [`panel_title`], `[x0, -x1, 0, 0]`: a box is across a
/// label where its left edge is left of the label's right and its right edge right of its left.
#[allow(clippy::cast_precision_loss)]
fn across(rects: &[QuantRect]) -> Latest {
    let mut out = Latest::default();
    for r in rects {
        out.push([r.x0 as f64, -(r.x1 as f64), 0.0, 0.0]);
    }
    out
}

/// The label under a vertical chart's column: its nearest line, holding one label, and the lines
/// below it the label wraps onto — under a line apart, inside the column's slot, and only where the
/// first line fills most of the slot or a line ends in a hyphen.
///
/// `wraps` reads every line the label wraps onto (decision #92): where two categories' first lines
/// read alike, each is a name wrapped onto the lines under it.
fn below_label(
    labels: &[Label],
    mut cand: Vec<usize>,
    slot: (i64, i64),
    wraps: bool,
) -> Option<Vec<usize>> {
    cand.sort_by_key(|&k| (labels[k].y0, labels[k].x0));
    let mut lines: Vec<Vec<usize>> = Vec::new();
    for k in cand {
        match lines.last_mut() {
            Some(line) if 2 * (labels[k].y0 - labels[line[0]].y0) <= labels[k].h => line.push(k),
            _ => lines.push(vec![k]),
        }
    }
    let mut out: Vec<usize> = Vec::new();
    for line in lines {
        let [k] = line[..] else {
            if out.is_empty() {
                return None;
            }
            break;
        };
        if let Some(&first) = out.first() {
            let (l, prev) = (&labels[k], &labels[*out.last().expect("a line")]);
            let wrapped = wraps
                || out.iter().any(|&o| labels[o].text.ends_with(['-', '–']))
                || 10 * (labels[first].x1 - labels[first].x0) >= 6 * (slot.1 - slot.0);
            if 5 * (l.y0 - prev.y1) > 4 * l.h || !wrapped || l.x0 < slot.0 || l.x1 > slot.1 {
                break;
            }
        }
        out.push(k);
    }
    (!out.is_empty()).then_some(out)
}

/// A series' name set beside its bar (decision #92): the lines just left of its bar in the chart's
/// first column, or else just right of it in the last — each level with the bar, within a column's
/// width of it, none a number but a year nor as long as a line of prose, and stacked each a line
/// under the one before.
///
/// **Only the labels [`Reach`] finds level with the bar, beside it, are read** (review), where
/// reading every label, and the chart's columns, for each series was quadratic in a page's labels
/// and a chart's bars. `used` are the labels other cells and names hold, and `taken`, sorted, the
/// panels' titles.
fn beside(
    fill: Fill,
    chart: &Chart,
    labels: &[Label],
    ink: &[Bar],
    (used, taken): (&HashSet<usize>, &[usize]),
    reach: &mut Reach,
) -> Vec<usize> {
    let first = chart.groups.iter().flatten().next();
    let last = chart.groups.iter().flatten().next_back();
    for (column, left) in [(first, true), (last, false)] {
        let Some(column) = column else { continue };
        let Some(r) = column
            .segs
            .iter()
            .map(|&s| ink[s])
            .find(|b| b.fill.same(fill))
            .map(|b| b.rect)
        else {
            continue;
        };
        let width = column.thickness();
        let side = if left {
            QuantRect {
                x0: r.x0 - width,
                y0: r.y0,
                x1: r.x0,
                y1: r.y1,
            }
        } else {
            QuantRect {
                x0: r.x1,
                y0: r.y0,
                x1: r.x1 + width,
                y1: r.y1,
            }
        };
        let mut lines: Vec<usize> = reach
            .level
            .touching(side)
            .into_iter()
            .filter(|&k| {
                let l = &labels[k];
                !used.contains(&k)
                    && taken.binary_search(&k).is_err()
                    && (r.y0..=r.y1).contains(&l.cy())
                    && (number(&l.text).is_none() || is_year(&l.text))
                    && l.text.chars().count() < crate::tracks::PROSE_LINE_CHARS
                    && if left {
                        l.x1 <= r.x0 && r.x0 - l.x1 <= width
                    } else {
                        l.x0 >= r.x1 && l.x0 - r.x1 <= width
                    }
            })
            .collect();
        lines.sort_by_key(|&k| (labels[k].y0, k));
        if !lines.is_empty()
            && lines
                .windows(2)
                .all(|w| 5 * (labels[w[1]].y0 - labels[w[0]].y1) <= 4 * labels[w[1]].h)
        {
            return lines;
        }
    }
    Vec::new()
}

/// The label beside a horizontal chart's bar: the labels whose right edge lies nearest the base,
/// lines stacked under a line apart.
fn beside_label(labels: &[Label], cand: Vec<usize>) -> Option<Vec<usize>> {
    let near = cand.iter().map(|&k| labels[k].x1).max()?;
    let mut first: Vec<usize> = cand
        .into_iter()
        .filter(|&k| 2 * (near - labels[k].x1) <= labels[k].h)
        .collect();
    first.sort_by_key(|&k| labels[k].y0);
    if first
        .windows(2)
        .any(|w| 5 * (labels[w[1]].y0 - labels[w[0]].y1) > 4 * labels[w[1]].h)
    {
        return None;
    }
    Some(first)
}

/// Whether a label is a line of prose: it opens lower-case and runs to a prose line's length, as a
/// paragraph's continuation lines do and a chart's categories do not.
fn prose(text: &str) -> bool {
    text.starts_with(char::is_lowercase) && text.chars().count() >= crate::tracks::PROSE_LINE_CHARS
}

/// Labels' text, in order, one space between.
fn joined(labels: &[Label], ks: &[usize]) -> String {
    ks.iter()
        .map(|&k| labels[k].text.as_str())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Whether a label is set on a bar of any chart: a fifth of its area or more. Decision #86: a
/// rectangle drawn round all of `chart`'s bars is the panel the chart is set on, not a bar, and a
/// label on it is on no ink — a chart drawn on a filled panel had every category refused.
///
/// `bars` is [`bars_box`] of the chart, and only the bars [`Reach`] finds touching the label are
/// read (review), where reading every bar for each category was quadratic in a page's bars.
fn on_ink(l: &Label, ink: &[Bar], bars: QuantRect, reach: &mut Reach) -> bool {
    let area = i128::from((l.x1 - l.x0).max(1)) * i128::from((l.y1 - l.y0).max(1));
    reach.ink.any_touching(l.rect(), |i| {
        let r = ink[i].rect;
        if r.x0 <= bars.x0 && r.y0 <= bars.y0 && r.x1 >= bars.x1 && r.y1 >= bars.y1 {
            return false;
        }
        let (w, h) = (
            l.x1.min(r.x1) - l.x0.max(r.x0),
            l.y1.min(r.y1) - l.y0.max(r.y0),
        );
        w > 0 && h > 0 && 5 * i128::from(w) * i128::from(h) > area
    })
}

/// What [`between`] read under a legend's swatches, over one chart's bars and with one reading's
/// cells held, lent to the swatches above.
#[derive(Debug, Default)]
struct Below {
    /// The last label found standing between a swatch and the bars.
    stood: Option<usize>,
    /// The last swatches found clear over a line of their names, each with left edges under which
    /// the topmost line of its name read there reads on to the lowest by the same lines.
    clear: Spans<(), Clear>,
    /// How many labels `clear` keeps level with its swatches.
    kept: usize,
}

/// A swatch with nothing between it and the bars but lines of its name and the labels level with
/// it.
#[derive(Debug)]
struct Clear {
    /// The swatch's foot: under it, the labels read.
    foot: i64,
    /// The topmost line of its name read there, and the lowest.
    lines: (usize, usize),
    /// The labels level with it, under its foot: any may stand between a swatch above and the
    /// bars.
    level: Vec<usize>,
}

/// Whether text stands between swatch `s`, above the chart's `bars`, and them: a label no cell
/// holds (`held`), no line of the swatch's name, which begins at `first`, and no number, whose
/// middle is below the swatch and above the bars, not level with the swatch, over the bars' width.
///
/// **Only the labels [`Reach`] finds over the bars' width between the two are read** (review),
/// where reading every label, and its number, for each swatch was quadratic in a page's labels.
/// **And a swatch is lent what was read under the swatches below it** (review), where each of a
/// column of swatches over the chart read every name line under it again: the last label found
/// standing is asked first, and where the last swatch found clear has lines of its name under it
/// that are lines of this name too, only the labels down to its foot are read, and those it found
/// level with it. They are where the topmost is and reads on to the lowest by the same lines under
/// this name's left edge. Asked from the bars up, as [`legend`] asks, a column's labels are read
/// once. **No more labels are kept level with swatches than the page has** (review), where names
/// in a row, with labels level with every swatch, kept the product of the two.
fn between(
    s: QuantRect,
    bars: QuantRect,
    labels: &[Label],
    held: Held,
    (first, ink): (usize, &[Bar]),
    reach: &mut Reach,
    below: &mut Below,
) -> bool {
    let sy = (s.y0 + s.y1).div_euclid(2);
    let Reach {
        level,
        number,
        chains,
        ..
    } = reach;
    // A label that may stand between any swatch and the bars: no cell holds it, no number, over
    // the bars' width, its middle above them.
    let may = |o: usize| {
        let x = &labels[o];
        !held.has(o) && !number[o] && x.cy() < bars.y0 && x.x1 > bars.x0 && x.x0 < bars.x1
    };
    let flat = |o: usize| 5 * (labels[o].cy() - sy).abs() <= 3 * labels[o].h;
    let stands = |o: usize, chains: &mut Chains| {
        may(o) && s.y1 < labels[o].cy() && !flat(o) && !chains.holds(first, o, labels, ink)
    };
    if below.stood.is_some_and(|o| stands(o, chains)) {
        return true;
    }
    let x0 = labels[first].x0;
    let mut flats = Vec::new();
    // The topmost and lowest lines of the name read under the swatch.
    let mut own: Option<(usize, usize)> = None;
    let and = |own: Option<(usize, usize)>, o: usize| {
        let (top, low) = own.unwrap_or((o, o));
        Some((
            if labels[o].y0 < labels[top].y0 {
                o
            } else {
                top
            },
            if labels[o].y0 > labels[low].y0 {
                o
            } else {
                low
            },
        ))
    };
    let lent =
        (below.clear.get((), x0)).filter(|(c, _)| chains.holds(first, c.lines.0, labels, ink));
    if let Some((c, _)) = lent {
        own = Some(c.lines);
        for &o in &c.level {
            if flat(o) {
                flats.push(o);
            } else if stands(o, chains) {
                below.stood = Some(o);
                return true;
            } else if s.y1 < labels[o].cy() {
                own = and(own, o);
            }
        }
    }
    let to = lent.map_or(bars.y0 - 1, |(c, _)| c.foot);
    let band = QuantRect {
        x0: bars.x0 + 1,
        y0: s.y1 + 1,
        x1: bars.x1 - 1,
        y1: to,
    };
    let mut stood = None;
    level.any_touching(band, |o| {
        let cy = labels[o].cy();
        if !may(o) || cy <= s.y1 || cy > to {
            return false;
        }
        if flat(o) {
            flats.push(o);
            return false;
        }
        if chains.holds(first, o, labels, ink) {
            own = and(own, o);
            return false;
        }
        stood = Some(o);
        true
    });
    if stood.is_some() {
        below.stood = stood;
        return true;
    }
    // Lent only where a line of the name was read past: elsewhere a swatch above reads little more
    // for want of it.
    if let Some(lines) = own {
        let (upto, edges) = match lent {
            // Down to the lines lent, whose edges are known.
            Some((c, edges)) if c.lines.1 == lines.1 => (c.lines.0, edges),
            _ => (lines.1, Edges::ALL),
        };
        let edges = edges.and(chains.last(lines.0, x0, labels[upto].y0, labels, ink).1);
        // No more labels kept than the page has: past that, a swatch above reads its own again.
        let last = (below.clear.0.get(&((), edges.lo))).map_or(0, |(_, c)| c.level.len());
        let kept = below.kept - last + flats.len();
        if kept <= labels.len() {
            below.kept = kept;
            let clear = Clear {
                foot: s.y1,
                lines,
                level: flats,
            };
            below.clear.keep((), (clear, edges), usize::MAX);
        }
    }
    false
}

/// Whether name `l` of swatch `s` runs into the next entry: a small bar or dot other than `s`
/// whose middle lies inside the name, level with it.
///
/// **Only the bars and dots [`Reach`] finds inside the name are read** (review), where reading
/// every one for each swatch was quadratic in a page's bars.
fn runs_into(l: &Label, s: &Bar, ink: &[Bar], dots: &[Bar], reach: &mut Reach) -> bool {
    let q = (3 * l.h).div_euclid(5);
    let inside = QuantRect {
        x0: l.x0 + 1,
        y0: l.cy() - q,
        x1: l.x1 - 1,
        y1: l.cy() + q,
    };
    reach.marks.any_touching(inside, |i| {
        let o = ink.get(i).unwrap_or_else(|| &dots[i - ink.len()]);
        o != s
            && o.rect.x1 - o.rect.x0 <= 2500
            && o.rect.y1 - o.rect.y0 <= 2500
            && 5 * ((o.rect.y0 + o.rect.y1).div_euclid(2) - l.cy()).abs() <= 3 * l.h
            && l.x0 < (o.rect.x0 + o.rect.x1).div_euclid(2)
            && (o.rect.x0 + o.rect.x1).div_euclid(2) < l.x1
    })
}

/// The labels set just right of swatch `s` and level with its middle: each a name it may carry.
fn beside_swatch(s: QuantRect, labels: &[Label], reach: &mut Reach) -> Vec<usize> {
    let sy = (s.y0 + s.y1).div_euclid(2);
    let beside = QuantRect {
        x0: s.x1,
        y0: sy,
        x1: s.x1,
        y1: sy,
    };
    reach
        .named
        .touching(beside)
        .into_iter()
        .filter(|&k| {
            let l = &labels[k];
            0 <= l.x0 - s.x1 && l.x0 - s.x1 <= 2 * l.h && 5 * (l.cy() - sy).abs() <= 3 * l.h
        })
        .collect()
}

/// The legend's name for `fill`: the one label beside a small swatch of that colour, near this
/// chart and nearer it than any other bars of the colour, with nothing but the chart's own labels
/// between a legend above it and its bars; the nearest such name, unless another name stands
/// almost as near. Decision #88: a swatch is a small rectangle or a dot, and never a rounded bar.
///
/// **A swatch's name is read once, from the labels [`Reach`] finds beside it** (review),
/// where reading every label for each swatch — any small bar of the colour on the page — was
/// quadratic in its bars. **Only the swatches naming a label, of a near colour, that [`Reach`]
/// finds near the chart are weighed, and only the bars and charts of the colour it finds near a swatch** (review), where
/// reading every bar on the page for each series, and for each swatch, was quadratic in a page's
/// bars. `mine` are the chart's own bars, sorted, and `held` the labels
/// its cells hold.
#[allow(clippy::too_many_arguments)]
fn legend(
    fill: Fill,
    mine: &[usize],
    labels: &[Label],
    ink: &[Bar],
    dots: &[Bar],
    (bars, near): (QuantRect, QuantRect),
    boxes: &[(QuantRect, Fill)],
    held: Held,
    reach: &mut Reach,
) -> Option<usize> {
    let ours = |i: &usize| mine.binary_search(i).is_ok();
    let dist = |r: QuantRect, x: i64, y: i64| -> i64 {
        let dx = (r.x0 - x).max(0).max(x - r.x1);
        let dy = (r.y0 - y).max(0).max(y - r.y1);
        hypot_floor(dx, dy)
    };
    let far = (bars.x1 - bars.x0).max(bars.y1 - bars.y0);
    let around = QuantRect {
        x0: near.x0 - far,
        y0: near.y0 - far,
        x1: near.x1 + far,
        y1: near.y1 + far,
    };
    let mut found: Vec<(i64, usize)> = Vec::new();
    let mut above: Vec<(QuantRect, i64, usize)> = Vec::new();
    for i in reach.swatches(fill, around, (labels, ink, dots)) {
        let s = ink.get(i).unwrap_or_else(|| &dots[i - ink.len()]);
        if (i < ink.len() && ours(&i)) || !s.fill.near(fill) {
            continue;
        }
        let (sx, sy) = (
            (s.rect.x0 + s.rect.x1).div_euclid(2),
            (s.rect.y0 + s.rect.y1).div_euclid(2),
        );
        let d = dist(near, sx, sy);
        if d > far {
            continue; // too far to be this chart's
        }
        let k = reach.entry[&i];
        // Within `d` of the swatch: touching the square `d` each way of its middle.
        let square = QuantRect {
            x0: sx - d,
            y0: sy - d,
            x1: sx + d,
            y1: sy + d,
        };
        if reach.charted.get_mut(&fill).is_some_and(|n| {
            n.any_touching(square, |b| {
                let (b, f) = boxes[b];
                f.same(fill) && b != bars && dist(b, sx, sy) < d
            })
        }) {
            continue; // nearer another chart of the colour
        }
        let swatch = i128::from(s.rect.x1 - s.rect.x0) * i128::from(s.rect.y1 - s.rect.y0);
        if fill.count != 0 && {
            reach.painted(fill, ink).any_touching(square, |oi| {
                let o = &ink[oi];
                o.fill.same(fill)
                    && !ours(&oi)
                    && i128::from(o.rect.x1 - o.rect.x0) * i128::from(o.rect.y1 - o.rect.y0)
                        > 4 * swatch
                    && dist(o.rect, sx, sy) < d
            })
        } {
            continue; // bars of its colour stand nearer: another chart's legend
        }
        if sy < bars.y0 {
            above.push((s.rect, d, k)); // asked whether text stands between, from the bars up
            continue;
        }
        found.push((d, k));
    }
    // From the bars up, so each swatch is lent what was read under those below it ([`between`]).
    above.sort_unstable_by_key(|&(r, _, k)| (std::cmp::Reverse(r.y1), k));
    let mut below = Below::default();
    for (r, d, k) in above {
        if !between(r, bars, labels, held, (k, ink), reach, &mut below) {
            found.push((d, k));
        }
    }
    found.sort_unstable();
    let &(d, k) = found.first()?;
    let near = found.iter().filter(|&&(od, _)| od < 2 * d + 500);
    (reach.chains)
        .alike(near.map(|&(_, ok)| ok), labels, ink)
        .then_some(k)
}

/// A legend name and the lines it wraps onto ([`Chains::step`]), for a test to read whole.
#[cfg(test)]
fn wrapped_name(labels: &[Label], first: usize, ink: &[Bar], reach: &mut Reach) -> Vec<usize> {
    let mut out = vec![first];
    while let (Some(k), _) = reach
        .chains
        .step(out[out.len() - 1], labels[first].x0, 0, labels, ink)
    {
        out.push(k);
    }
    out
}

/// The title of a chart of one colour: the block of lines nearest above it, within four lines,
/// each the only label on its line over the chart, ending in no full stop and holding no number
/// but a year. Decision #87: over any part of the chart — a title set flush left and shorter than
/// half the chart's width had named nothing.
pub(crate) fn title(labels: &[Label], chart: QuantRect, used: &[usize]) -> Option<usize> {
    let above: Vec<usize> = (0..labels.len())
        .filter(|&k| !used.contains(&k) && over(&labels[k], chart))
        .collect();
    title_among(labels, &above, |first| {
        labels.iter().filter(|o| level(o, first, chart)).count()
    })
}

/// [`title`] for a bar chart, `used` the labels held: **only the labels [`Reach`] finds over the chart, and
/// level with the title over its width, are read** (review), where reading every label for each
/// chart was quadratic in a page's labels and bars.
fn title_near(labels: &[Label], chart: QuantRect, used: Held, reach: &mut Reach) -> Option<usize> {
    let top = QuantRect {
        y1: chart.y0,
        ..chart
    };
    let mut above = reach.over.touching(top);
    above.retain(|&k| !used.has(k) && over(&labels[k], chart));
    title_among(labels, &above, |first| {
        let q = (3 * first.h).div_euclid(10);
        let line = QuantRect {
            x0: chart.x0,
            y0: first.base - q,
            x1: chart.x1,
            y1: first.base + q,
        };
        let mut count = 0;
        reach.bases.any_touching(line, |o| {
            count += usize::from(level(&labels[o], first, chart));
            count > 1
        });
        count
    })
}

/// Whether `l` stands just over `chart`: its foot above the chart's top within four of its heights,
/// over the chart's width.
fn over(l: &Label, chart: QuantRect) -> bool {
    l.y1 <= chart.y0 && chart.y0 - l.y1 <= 4 * l.h && l.x0 < chart.x1 && chart.x0 < l.x1
}

/// Whether `o` stands on the line of title `first` over `chart`'s width.
fn level(o: &Label, first: &Label, chart: QuantRect) -> bool {
    10 * (o.base - first.base).abs() <= 3 * first.h && o.x1 > chart.x0 && o.x0 < chart.x1
}

/// [`title`] among the labels `above` the chart, `alone` counting those on the title's line — at
/// least as far as two.
fn title_among(
    labels: &[Label],
    above: &[usize],
    alone: impl FnOnce(&Label) -> usize,
) -> Option<usize> {
    let &first = above
        .iter()
        .max_by_key(|&&k| (labels[k].y1, std::cmp::Reverse(k)))?;
    let alone = alone(&labels[first]) == 1;
    let text = &labels[first].text;
    if !alone || text.ends_with('.') || !only_years(text) {
        return None;
    }
    // Only a one-line title names a column: a cell holds one label.
    if above.iter().any(|&k| {
        k != first
            && 0 <= labels[first].y0 - labels[k].y1
            && 5 * (labels[first].y0 - labels[k].y1) <= 3 * labels[k].h
    }) {
        return None;
    }
    Some(first)
}

/// Whether every number in `text` is a year.
fn only_years(text: &str) -> bool {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|t| t.chars().any(|c| c.is_ascii_digit()))
        .all(is_year)
}

/// A number as charts print one, exactly.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Value {
    /// The digits, signed, with the decimals' digits after them.
    mantissa: i128,
    /// How many of them are decimals.
    scale: u32,
    /// The power of ten its unit stands for (decision #92): three for `k`, six for `m`, nine for
    /// `bn` or `b`, nought for any other.
    unit: u32,
}

impl Value {
    /// Its size, whatever its sign: a pie's slice for a negative number is drawn as large as its
    /// size (decision #90).
    pub(crate) fn abs(self) -> Self {
        Self {
            mantissa: self.mantissa.abs(),
            ..self
        }
    }
}

impl PartialOrd for Value {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Value {
    /// By size, its unit's included: `4.0bn` is larger than `600m`.
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        let scale = self.scale.max(other.scale);
        let unit = self.unit.min(other.unit);
        let size = |v: &Value| {
            v.mantissa
                .saturating_mul(10i128.pow(scale - v.scale))
                .saturating_mul(10i128.pow(v.unit - unit))
        };
        size(self).cmp(&size(other))
    }
}

/// `text` as a number: an optional sign or bracket, an optional currency sign, digits — grouped in
/// threes by commas, or not at all — an optional decimal part, an optional unit (`%`, `x`, `k`,
/// `m`, `bn`, `b`, `pp`) and an optional closing bracket. Anything else is not a number.
pub(crate) fn number(text: &str) -> Option<Value> {
    let s: Vec<char> = text.chars().collect();
    let mut i = 0;
    let lead = s.first().copied().filter(|c| "(-−–+".contains(*c));
    if lead.is_some() {
        i += 1;
    }
    if s.get(i).is_some_and(|c| "$€£¥".contains(*c)) {
        i += 1;
    }
    let digits = |i: usize| s[i..].iter().take_while(|c| c.is_ascii_digit()).count();
    let first = digits(i);
    if first == 0 || first > 18 {
        return None;
    }
    let mut whole: String = s[i..i + first].iter().collect();
    i += first;
    if s.get(i) == Some(&',') {
        if first > 3 {
            return None;
        }
        while s.get(i) == Some(&',') {
            if digits(i + 1) != 3 || whole.len() > 15 {
                return None;
            }
            whole.extend(&s[i + 1..i + 4]);
            i += 4;
        }
    }
    let mut decimals = String::new();
    if s.get(i) == Some(&'.') && digits(i + 1) > 0 {
        let n = digits(i + 1).min(6);
        if digits(i + 1) > 6 {
            return None;
        }
        decimals = s[i + 1..i + 1 + n].iter().collect();
        i += 1 + n;
    }
    if s.get(i).is_some_and(|c| c.is_whitespace()) {
        i += 1;
    }
    let rest: String = s[i..].iter().collect::<String>().to_lowercase();
    let unit = ["%", "x", "k", "m", "bn", "b", "pp"]
        .into_iter()
        .find(|u| rest.starts_with(u));
    i += unit.map_or(0, |u| u.chars().count());
    let closed = s.get(i) == Some(&')');
    if closed {
        i += 1;
    }
    if i != s.len() {
        return None;
    }
    let mantissa: i128 = format!("{whole}{decimals}").parse().ok()?;
    let negative = matches!(lead, Some('-' | '−' | '–')) || (lead == Some('(') && closed);
    Some(Value {
        mantissa: if negative { -mantissa } else { mantissa },
        scale: decimals.len() as u32,
        unit: match unit {
            Some("k") => 3,
            Some("m") => 6,
            Some("bn" | "b") => 9,
            _ => 0,
        },
    })
}

/// A year: four digits, 19xx or 20xx.
pub(crate) fn is_year(text: &str) -> bool {
    text.len() == 4
        && text.chars().all(|c| c.is_ascii_digit())
        && (text.starts_with("19") || text.starts_with("20"))
}

/// `dx² + dy²`, exact: two squares of an `i64` cannot overflow a `u128`.
fn sum_of_squares(dx: i64, dy: i64) -> u128 {
    let (x, y) = (u128::from(dx.unsigned_abs()), u128::from(dy.unsigned_abs()));
    x * x + y * y
}

/// The length of `(dx, dy)`, rounded down. Integer arithmetic: `f64::hypot` calls the platform's
/// libm, which need not agree with another operating system's in the last place.
pub(crate) fn hypot_floor(dx: i64, dy: i64) -> i64 {
    i64::try_from(sum_of_squares(dx, dy).isqrt()).unwrap_or(i64::MAX)
}

/// The length of `(dx, dy)`, rounded to the nearest whole number: `n + 1` where `dx² + dy²`
/// exceeds `n² + n`, `n` its root rounded down — the root of a whole number is never a half.
pub(crate) fn hypot_round(dx: i64, dy: i64) -> i64 {
    let s = sum_of_squares(dx, dy);
    let n = s.isqrt();
    i64::try_from(n + u128::from(s - n * n > n)).unwrap_or(i64::MAX)
}

/// Whether a label opens with a value: an optional bracket and currency sign, then digits, a
/// point, digits. Decision #87: a range of two values, `$1.00bn–$5.00bn`, names a category, not a
/// value fused to one — a survey's brackets of firm size had every category refused.
fn starts_with_value(text: &str) -> bool {
    let t = text.strip_prefix('(').unwrap_or(text);
    let t = t.strip_prefix(['$', '€', '£', '¥']).unwrap_or(t);
    let d = t.chars().take_while(char::is_ascii_digit).count();
    let range = text.split_once(['–', '-']).is_some_and(|(a, b)| {
        number(a.trim()).is_some()
            && b.split_whitespace()
                .next()
                .is_some_and(|b| number(b).is_some())
    });
    d > 0
        && t[d..].starts_with('.')
        && t[d + 1..].starts_with(|c: char| c.is_ascii_digit())
        && !range
}

/// Whether the numbers agree with their bars in order: no bar a tenth longer than another carries
/// a smaller number, and none a third longer carries one not larger. Positive numbers only, and two
/// of them at least.
fn in_order(points: &[(i64, Value)]) -> bool {
    let zero = Value {
        mantissa: 0,
        scale: 0,
        unit: 0,
    };
    let mut pts: Vec<(i64, Value)> = points
        .iter()
        .copied()
        .filter(|(l, v)| *l > 0 && *v > zero)
        .collect();
    if pts.len() < 2 {
        return false;
    }
    // By length, each with the largest number of those no longer (review): a bar's number is out of
    // order where the largest of the bars a tenth shorter is larger, or of those a third shorter
    // not smaller — where comparing every pair was quadratic in a chart's bars. A number reads below
    // 10^24 with six decimals at most, and a unit 10^9 at most, so `Value`'s order is exact.
    pts.sort_by_key(|p| p.0);
    let mut most: Vec<Value> = Vec::with_capacity(pts.len());
    for &(_, v) in &pts {
        most.push(most.last().map_or(v, |&m| m.max(v)));
    }
    pts.iter().all(|&(l2, v2)| {
        let tenth = pts.partition_point(|&(l1, _)| 10 * l1 < 9 * l2);
        let third = pts.partition_point(|&(l1, _)| 4 * l1 < 3 * l2);
        !(tenth > 0 && most[tenth - 1] > v2 || third > 0 && most[third - 1] >= v2)
    })
}

/// The table from what a chart printed: a header row of its series' names, then a row per
/// category — a cell for each label, none where nothing was printed.
fn build(
    page: u32,
    f: &Found,
    labels: &[Label],
    runs: &[TrackRun<'_>],
    alloc: &mut IdAllocator,
) -> Result<DetectedTable, EngineError> {
    table_of(
        page,
        &f.headers,
        &f.rows,
        &f.panels,
        labels,
        runs,
        alloc,
        ethos_parser_core::TABLE_DETECTION_CHARTS_V3,
    )
}

/// A chart's table from what it printed (`bar-labels-v1`, and `point-labels-v1`'s too): a header
/// row of its series' names — each the labels of one name, or none — then a row per category, a
/// cell for each label and none where nothing was printed.
#[allow(clippy::too_many_arguments)]
pub(crate) fn chart_table(
    page: u32,
    headers: &[Vec<usize>],
    rows: &[(Vec<usize>, Vec<Option<usize>>)],
    panels: &[(Vec<usize>, usize)],
    labels: &[Label],
    runs: &[TrackRun<'_>],
    alloc: &mut IdAllocator,
    rule: &str,
) -> Result<DetectedTable, EngineError> {
    let rows: Rows = rows
        .iter()
        .map(|(c, v)| {
            let printed = v.iter().enumerate().filter_map(|(i, k)| k.map(|k| (i, k)));
            (c.clone(), printed.collect())
        })
        .collect();
    table_of(page, headers, &rows, panels, labels, runs, alloc, rule)
}

/// [`chart_table`] from rows whose numbers are held by column, sorted.
#[allow(clippy::too_many_arguments)]
fn table_of(
    page: u32,
    headers: &[Vec<usize>],
    rows: &Rows,
    panels: &[(Vec<usize>, usize)],
    labels: &[Label],
    runs: &[TrackRun<'_>],
    alloc: &mut IdAllocator,
    rule: &str,
) -> Result<DetectedTable, EngineError> {
    let id = alloc.next(IdKind::Table)?;
    let mut cells = Vec::new();
    let mut place = |row: usize, column: usize, colspan: u32, ks: &[usize]| {
        let mut run_indices: Vec<usize> = ks
            .iter()
            .flat_map(|&k| labels[k].runs.iter().copied())
            .collect();
        run_indices.sort_unstable();
        let mut rect = labels[ks[0]].rect();
        for &k in &ks[1..] {
            let r = labels[k].rect();
            rect = QuantRect {
                x0: rect.x0.min(r.x0),
                y0: rect.y0.min(r.y0),
                x1: rect.x1.max(r.x1),
                y1: rect.y1.max(r.y1),
            };
        }
        let text: String = run_indices.iter().map(|&i| runs[i].text).collect();
        cells.push(DetectedCell {
            header: false,
            position: ethos_parser_core::TableCellPosition {
                row: row as u32,
                column: column as u32,
                rowspan: 1,
                colspan,
                table_id: id.clone(),
            },
            rect,
            run_indices,
            text,
        });
    };
    // Decision #91: small multiples' panels, each title over its columns, the series' names under.
    let top = usize::from(!panels.is_empty());
    let mut at = 1;
    for (title, n) in panels {
        if !title.is_empty() {
            place(0, at, *n as u32, title);
        }
        at += n;
    }
    for (c, h) in headers.iter().enumerate() {
        if !h.is_empty() {
            place(top, c + 1, 1, h);
        }
    }
    for (r, (category, values)) in rows.iter().enumerate() {
        place(r + 1 + top, 0, 1, category);
        for &(c, k) in values {
            place(r + 1 + top, c + 1, 1, &[k]);
        }
    }
    let rect = cells
        .iter()
        .map(|c| c.rect)
        .reduce(|a, r| QuantRect {
            x0: a.x0.min(r.x0),
            y0: a.y0.min(r.y0),
            x1: a.x1.max(r.x1),
            y1: a.y1.max(r.y1),
        })
        .expect("a table has cells");
    Ok(DetectedTable {
        id,
        page,
        rect,
        rows: (rows.len() + 1 + top) as u32,
        columns: headers.len() as u32 + 1,
        cells,
        check: not_a_lattice(),
        tagged_check: None,
        rule: rule.to_string(),
    })
}

/// The cross-check a chart's table carries: `NotApplicable`, always.
///
/// The geometric half of the check asks the cells' boxes to tile the table's; a chart's cells are
/// its labels where the page set them — a category under its bar, a value over it, a series'
/// name in the legend — and never tile anything.
fn not_a_lattice() -> LocatorCheck {
    LocatorCheck {
        check_id: ethos_parser_core::LOCATOR_CHECK_V1.to_string(),
        check_version: "1".to_string(),
        outcome: CheckStatus::NotApplicable {
            reason: "a chart's cells are its labels where the page set them, not boxes tiling a \
                     grid, so the geometric-vs-structural cross-check does not apply"
                .to_string(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ethos_parser_core::Profile;

    fn alloc() -> IdAllocator {
        IdAllocator::new(Profile::default().profile_sha256().expect("hashes"))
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

    /// A bar from `(x0, y0)` to `(x1, y1)` points.
    fn bar(x0: i64, y0: i64, x1: i64, y1: i64, fill: Fill) -> Bar {
        Bar {
            rect: QuantRect {
                x0: x0 * 100,
                y0: y0 * 100,
                x1: x1 * 100,
                y1: y1 * 100,
            },
            fill,
            rounded: false,
        }
    }

    const PAGE: i128 = 61_200 * 79_200;

    fn found(runs: &[TrackRun<'_>], bars: &[Bar]) -> Vec<DetectedTable> {
        detect(1, runs, bars, &[], PAGE, &mut alloc()).expect("detects")
    }

    /// The grid as text: one row per line, cells by `|`, an empty slot empty.
    fn grid(t: &DetectedTable) -> Vec<String> {
        (0..t.rows)
            .map(|r| {
                (0..t.columns)
                    .map(|c| {
                        t.cells
                            .iter()
                            .find(|x| x.position.row == r && x.position.column == c)
                            .map_or("", |x| x.text.as_str())
                    })
                    .collect::<Vec<_>>()
                    .join("|")
            })
            .collect()
    }

    /// Four bars on a base at y=300, their values over them, years under them, a title above.
    fn four_years(
        values: [&'static str; 4],
        heights: [i64; 4],
    ) -> (Vec<TrackRun<'static>>, Vec<Bar>) {
        let blue = rgb(0, 300, 800);
        let years = ["2020", "2021", "2022", "2023"];
        let mut runs = vec![run(150, 182, 30, "Solar")];
        let mut bars = Vec::new();
        for k in 0..4 {
            let x = 100 + 40 * k as i64;
            bars.push(bar(x, 300 - heights[k], x + 30, 300, blue));
            runs.push(run(x + 5, 300 - heights[k] - 3, 20, values[k]));
            runs.push(run(x + 3, 312, 24, years[k]));
        }
        (runs, bars)
    }

    /// Small multiples (decision #91): three panels of horizontal bars at x = 100, 200 and 300 —
    /// each row a bar of each series, its length twice its number, the number just past its end —
    /// sharing the category column at the left, a legend over it and a title over each panel.
    /// `one` draws the first series alone, with no legend.
    fn panels(
        values: [[(&'static str, &'static str); 3]; 3],
        titles: [&'static str; 3],
        one: bool,
    ) -> (Vec<TrackRun<'static>>, Vec<Bar>) {
        let (a, b) = (rgb(0, 300, 800), rgb(0, 900, 900));
        let mut runs = Vec::new();
        let mut bars = Vec::new();
        if !one {
            runs.extend([run(28, 76, 20, "2024"), run(68, 76, 20, "2022")]);
            bars.extend([bar(20, 70, 26, 76, a), bar(60, 70, 66, 76, b)]);
        }
        for (p, x) in [100, 200, 300].into_iter().enumerate() {
            if !titles[p].is_empty() {
                runs.push(run(x, 90, 40, titles[p]));
            }
            for (r, &(u, v)) in values[p].iter().enumerate() {
                let y = 100 + 30 * r as i64;
                let (lu, lv): (i64, i64) = (u.parse().unwrap(), v.parse().unwrap());
                bars.push(bar(x, y, x + 2 * lu, y + 8, a));
                runs.push(run(x + 2 * lu + 2, y + 7, 10, u));
                if !one {
                    bars.push(bar(x, y + 9, x + 2 * lv, y + 17, b));
                    runs.push(run(x + 2 * lv + 2, y + 16, 10, v));
                }
            }
        }
        // Each category level with its row's bars.
        let middle = if one { 7 } else { 12 };
        for (r, cat) in ["North", "South", "East"].into_iter().enumerate() {
            runs.push(run(20, 100 + middle + 30 * r as i64, 60, cat));
        }
        (runs, bars)
    }

    const PANELS: [[(&str, &str); 3]; 3] = [
        [("10", "16"), ("20", "14"), ("30", "24")],
        [("15", "20"), ("25", "19"), ("35", "29")],
        [("5", "11"), ("15", "21"), ("25", "19")],
    ];

    /// **Small multiples read as one table** (decision #91): a row per category, each panel's
    /// columns under its title — a cell spanning them — and the legend's names under the first
    /// panel's alone, for each printed label sits in one cell. A title set between the legend and
    /// its panel no longer hides the legend; a title may run to two lines; and a row a panel draws
    /// one bar of still reads.
    #[test]
    fn small_multiples_read_as_one_table() {
        // The middle panel's last row prints 0 for its second series and draws no bar for it.
        let mut values = PANELS;
        values[1][2] = ("35", "0");
        let (mut runs, bars) = panels(values, ["Alpha", "Beta", "Gamma"], false);
        let beta = runs.iter().position(|r| r.text == "Beta").expect("there");
        runs.insert(beta, run(200, 80, 40, "Group "));
        let t = found(&runs, &bars);
        assert_eq!(t.len(), 1, "{t:?}");
        assert_eq!(
            grid(&t[0]),
            vec![
                "|Alpha||Group Beta||Gamma|",
                "|2024|2022||||",
                "North|10|16|15|20|5|11",
                "South|20|14|25|19|15|21",
                "East|30|24|35||25|19"
            ]
        );
        let spans: Vec<(u32, u32)> = t[0]
            .cells
            .iter()
            .filter(|c| c.position.row == 0)
            .map(|c| (c.position.column, c.position.colspan))
            .collect();
        assert_eq!(spans, vec![(1, 2), (3, 2), (5, 2)]);
        for cell in &t[0].cells {
            let joined: String = cell.run_indices.iter().map(|&i| runs[i].text).collect();
            assert_eq!(cell.text, joined);
        }
    }

    /// **A name read for one panel names no later panel's series**: the first panel draws one series
    /// and the next two draw both, so the legend's second name is read first under the second
    /// panel, and the third's is left empty — a printed label sits in one cell.
    #[test]
    fn a_name_one_panel_reads_names_no_later_panel() {
        let (runs, bars) = panels(PANELS, ["Alpha", "Beta", "Gamma"], false);
        // The first panel's second series: its bars, and their numbers on its rows' lower lines.
        let first = |x: i64| (10_000..20_000).contains(&x);
        let bars: Vec<Bar> = bars
            .into_iter()
            .filter(|b| !(b.fill == rgb(0, 900, 900) && first(b.rect.x0)))
            .collect();
        let runs: Vec<TrackRun<'_>> = runs
            .into_iter()
            .filter(|r| !(first(r.x) && [11_600, 14_600, 17_600].contains(&r.y)))
            .collect();
        let t = found(&runs, &bars);
        assert_eq!(t.len(), 1, "{t:?}");
        assert_eq!(
            grid(&t[0]),
            vec![
                "|Alpha|Beta||Gamma|",
                "|2024||2022||",
                "North|10|15|20|5|11",
                "South|20|25|19|15|21",
                "East|30|35|29|25|19"
            ]
        );
    }

    /// **A swatch as far above or below its chart as the chart is wide names its series**, and one a
    /// quantum farther does not (decision #88): the swatches weighed are those within the chart's
    /// own span of it.
    #[test]
    fn a_swatch_as_far_off_as_the_chart_is_wide_names_its_series() {
        let blue = rgb(0, 300, 800);
        let rect = |x0, y0, x1, y1| QuantRect { x0, y0, x1, y1 };
        let chart = rect(10_000, 10_000, 20_000, 20_000);
        for (y, named) in [(0, Some(0)), (-1, None), (30_000, Some(0)), (30_001, None)] {
            let ink = [
                Bar {
                    rect: chart,
                    fill: blue,
                    rounded: false,
                },
                Bar {
                    rect: rect(14_900, y - 100, 15_100, y + 100),
                    fill: blue,
                    rounded: false,
                },
            ];
            let labels = [Label {
                runs: Vec::new(),
                x0: 15_300,
                y0: y - 500,
                x1: 18_000,
                y1: y + 500,
                h: 1000,
                base: y + 300,
                text: "North".to_string(),
            }];
            let mut reach = Reach::of(&labels, &ink, &[], &[]);
            let held = Held {
                own: &[],
                taken: &[],
            };
            let name = legend(
                blue,
                &[0],
                &labels,
                &ink,
                &[],
                (chart, chart),
                &[],
                held,
                &mut reach,
            );
            assert_eq!(name, named, "a swatch at y = {y}");
        }
    }

    /// **A bar of a swatch's colour a quantum nearer it than the chart takes its legend**, and one as
    /// near does not (decision #88): the bars nearer a swatch are read within a square as far each
    /// way as the chart.
    #[test]
    fn a_bar_a_quantum_nearer_than_the_chart_takes_its_legend() {
        let blue = rgb(0, 300, 800);
        let rect = |x0, y0, x1, y1| QuantRect { x0, y0, x1, y1 };
        let chart = rect(10_000, 10_000, 20_000, 20_000);
        let label = || Label {
            runs: Vec::new(),
            x0: 30_200,
            y0: 14_500,
            x1: 33_000,
            y1: 15_500,
            h: 1000,
            base: 15_300,
            text: "North".to_string(),
        };
        for (right, named) in [(20_001, None), (20_000, Some(0))] {
            let ink = [
                Bar {
                    rect: chart,
                    fill: blue,
                    rounded: false,
                },
                Bar {
                    rect: rect(29_900, 14_900, 30_100, 15_100),
                    fill: blue,
                    rounded: false,
                },
                Bar {
                    rect: rect(right - 1000, 14_500, right, 15_500),
                    fill: blue,
                    rounded: false,
                },
            ];
            let labels = [label()];
            let mut reach = Reach::of(&labels, &ink, &[], &[]);
            let held = Held {
                own: &[],
                taken: &[],
            };
            let name = legend(
                blue,
                &[0],
                &labels,
                &ink,
                &[],
                (chart, chart),
                &[],
                held,
                &mut reach,
            );
            assert_eq!(name, named, "a bar to x = {right}");
        }
    }

    /// **Panels of one series each are named by their titles** — years, here — one header row and
    /// no span.
    #[test]
    fn small_multiples_of_one_series_take_their_titles() {
        let (runs, bars) = panels(PANELS, ["2021", "2022", "2023"], true);
        let t = found(&runs, &bars);
        assert_eq!(t.len(), 1, "{t:?}");
        assert_eq!(
            grid(&t[0]),
            vec![
                "|2021|2022|2023",
                "North|10|15|5",
                "South|20|25|15",
                "East|30|35|25"
            ]
        );
    }

    /// **Panels read left to right while each reads**: a panel whose numbers disagree with its
    /// bars ends them, though one beyond it reads.
    #[test]
    fn a_panel_that_reads_nothing_ends_the_panels() {
        let (mut runs, bars) = panels(PANELS, ["Alpha", "Beta", "Gamma"], false);
        // The middle panel's first bar, its length for 15, printing 45.
        let k = runs
            .iter()
            .position(|r| r.text == "15" && r.x == 23200)
            .expect("there");
        runs[k].text = "45";
        let t = found(&runs, &bars);
        assert_eq!(t.len(), 1, "{t:?}");
        assert_eq!(grid(&t[0])[0], "|Alpha|");
        assert_eq!(grid(&t[0])[2], "North|10|16");
    }

    /// **Panels are panels only as small multiples**: untitled — a number over a panel, a line over
    /// all three or one far over each is no title — the first reads alone; a chart beside it that
    /// reads categories of its own ends them — the first reads alone, and that chart heads small
    /// multiples of its own; and one whose groups stand at other heights — all of them, or one of
    /// four — is none.
    #[test]
    fn only_titled_panels_at_the_categories_heights_are_one_table() {
        let (mut runs, bars) = panels(PANELS, ["", "", ""], false);
        runs.push(run(100, 80, 280, "Pay by region"));
        for (x, n, far) in [(100, "5", "One"), (200, "6", "Two"), (300, "7", "Three")] {
            runs.push(run(x, 94, 8, n));
            runs.push(run(x, 40, 30, far));
        }
        let t = found(&runs, &bars);
        assert_eq!(t.len(), 1, "{t:?}");
        assert_eq!(grid(&t[0])[0], "|2024|2022");
        // The middle panel with categories of its own, just left of its bars.
        let (mut runs, bars) = panels(PANELS, ["Alpha", "Beta", "Gamma"], false);
        for (r, cat) in ["N", "S", "E"].into_iter().enumerate() {
            runs.push(run(186, 112 + 30 * r as i64, 10, cat));
        }
        let t = found(&runs, &bars);
        assert!(t.iter().any(|t| t.columns == 3), "{t:?}");
        assert!(t.iter().all(|t| t.columns < 7), "{t:?}");
        // The last panel set lower than the categories.
        let (runs, bars) = panels(PANELS, ["Alpha", "Beta", "Gamma"], false);
        let bars: Vec<Bar> = bars
            .into_iter()
            .map(|b| {
                if b.rect.x0 == 30000 {
                    Bar {
                        rect: QuantRect {
                            y0: b.rect.y0 + 1300,
                            y1: b.rect.y1 + 1300,
                            ..b.rect
                        },
                        ..b
                    }
                } else {
                    b
                }
            })
            .collect();
        let runs: Vec<TrackRun<'static>> = runs
            .into_iter()
            .map(|mut r| {
                if r.x > 30000 && r.y > 10000 {
                    r.y += 1300;
                    r.rect = r.rect.map(|b| QuantRect {
                        y0: b.y0 + 1300,
                        y1: b.y1 + 1300,
                        ..b
                    });
                }
                r
            })
            .collect();
        let t = found(&runs, &bars);
        assert!(t.iter().all(|t| t.columns <= 5), "{t:?}");
        // The last panel drawing a fourth row no category stands beside: three groups of four.
        let (mut runs, mut bars) = panels(PANELS, ["Alpha", "Beta", "Gamma"], false);
        bars.push(bar(300, 190, 320, 198, rgb(0, 300, 800)));
        bars.push(bar(300, 199, 316, 207, rgb(0, 900, 900)));
        runs.push(run(322, 197, 10, "10"));
        runs.push(run(318, 206, 10, "8"));
        let t = found(&runs, &bars);
        assert!(t.iter().all(|t| t.columns <= 5), "{t:?}");
    }

    /// **A panel stands level with the last, each of its groups at one category's height, and its
    /// title is no other table's**: a chart set below, its left edge between two panels, ends none;
    /// a panel whose bars span two categories each is none; and a chart over the panels that reads
    /// their titles as its categories holds none of their runs.
    #[test]
    fn panels_keep_to_their_level_their_heights_and_their_titles() {
        let grey = rgb(500, 500, 500);
        let (runs, mut bars) = panels(PANELS, ["Alpha", "Beta", "Gamma"], false);
        bars.extend([bar(180, 300, 230, 308, grey), bar(180, 330, 220, 338, grey)]);
        let t = found(&runs, &bars);
        assert!(t.iter().any(|t| t.columns == 7), "{t:?}");
        // The last panel's bars twenty points thick, its first group over two categories.
        let (runs, bars) = panels(PANELS, ["Alpha", "Beta", "Gamma"], false);
        let (a, b) = (rgb(0, 300, 800), rgb(0, 900, 900));
        let mut bars: Vec<Bar> = bars.into_iter().filter(|b| b.rect.x0 != 30000).collect();
        bars.extend([
            bar(300, 100, 310, 120, a),
            bar(300, 121, 322, 141, b),
            bar(300, 160, 330, 180, a),
            bar(300, 181, 342, 201, b),
        ]);
        let mut runs: Vec<TrackRun<'static>> = runs
            .into_iter()
            .filter(|r| r.x <= 30000 || r.y < 10000)
            .collect();
        runs.extend([
            run(312, 113, 10, "5"),
            run(324, 134, 10, "11"),
            run(332, 173, 10, "15"),
            run(344, 194, 10, "21"),
        ]);
        let t = found(&runs, &bars);
        assert!(t.iter().all(|t| t.columns <= 5), "{t:?}");
        // A chart of two bars over the panels, the first two titles under them.
        let (mut runs, mut bars) = panels(PANELS, ["Alpha", "Beta", "Gamma"], false);
        bars.extend([bar(105, 60, 125, 80, grey), bar(205, 50, 225, 80, grey)]);
        runs.extend([run(110, 57, 10, "20"), run(210, 47, 10, "30")]);
        let t = found(&runs, &bars);
        let mut seen = std::collections::BTreeSet::new();
        assert!(
            t.iter()
                .flat_map(|t| &t.cells)
                .flat_map(|c| &c.run_indices)
                .all(|&i| seen.insert(i)),
            "{t:?}"
        );
    }

    /// Decision #92: three stacks at x = 100, 160 and 220, a billion forty points high, each a
    /// retention in millions under a capacity in billions, each number on its segment; each
    /// category two lines under its stack, the first lines repeating; `left` and `right` the names
    /// set beside the first stack's segments and the last's.
    fn stacks(
        left: [(i64, &'static str); 2],
        right: [(i64, &'static str); 2],
    ) -> (Vec<TrackRun<'static>>, Vec<Bar>) {
        let (a, b) = (rgb(0, 100, 400), rgb(500, 700, 900));
        let mut runs = Vec::new();
        let mut bars = Vec::new();
        for (k, ((low, high), (top, under))) in [
            (("600m", "2.0bn"), ("North ", "Coast")),
            (("450m", "1.5bn"), ("North ", "Hills")),
            (("400m", "1.0bn"), ("South ", "Coast")),
        ]
        .into_iter()
        .enumerate()
        {
            let x = 100 + 60 * k as i64;
            let (lo, hi) = ([24, 18, 16][k], [80, 60, 40][k]);
            bars.push(bar(x, 300 - lo, x + 30, 300, a));
            bars.push(bar(x, 300 - lo - hi, x + 30, 300 - lo, b));
            runs.push(run(x + 5, 300 - lo / 2 + 4, 20, low));
            runs.push(run(x + 5, 300 - lo - hi / 2 + 4, 20, high));
            runs.push(run(x + 2, 312, 26, top));
            runs.push(run(x + 2, 322, 26, under));
        }
        for (x, (y, name)) in [
            (50, left[0]),
            (50, left[1]),
            (260, right[0]),
            (260, right[1]),
        ] {
            if !name.is_empty() {
                runs.push(run(x, y, 40, name));
            }
        }
        (runs, bars)
    }

    /// **A stacked chart names its series beside it, in its units, its categories whole**
    /// (decision #92): the label set level with a series' segment, left of the first stack within
    /// a column's width, names it; `2.0bn` is larger than `600m`; and categories whose first lines
    /// repeat read the lines they wrap onto.
    #[test]
    fn a_stack_names_its_series_beside_it_in_its_units() {
        let (runs, bars) = stacks([(292, "Retention"), (240, "Capacity")], [(0, ""), (0, "")]);
        let t = found(&runs, &bars);
        assert_eq!(t.len(), 1, "{t:?}");
        assert_eq!(
            grid(&t[0]),
            vec![
                "|Retention|Capacity",
                "North Coast|600m|2.0bn",
                "North Hills|450m|1.5bn",
                "South Coast|400m|1.0bn"
            ]
        );
        // Set right of the last stack, level with its segments, they name them too.
        let (runs, bars) = stacks([(0, ""), (0, "")], [(296, "Retention"), (264, "Capacity")]);
        assert_eq!(grid(&found(&runs, &bars)[0])[0], "|Retention|Capacity");
    }

    /// **A name beside a bar is set beside it**: level with its segment, within a column's width,
    /// and no line as long as prose's — else the series is unnamed.
    #[test]
    fn only_a_name_set_beside_its_bar_names_it() {
        for left in [
            [(292, "Retention"), (180, "Capacity")],
            [(292, "Retention"), (240, "")],
        ] {
            let (runs, bars) = stacks(left, [(0, ""), (0, "")]);
            assert_eq!(grid(&found(&runs, &bars)[0])[0], "|Retention|");
        }
        // Further than a column's width from the stack.
        let (mut runs, bars) = stacks([(292, "Retention"), (0, "")], [(0, ""), (0, "")]);
        runs.push(run(10, 240, 40, "Capacity"));
        assert_eq!(grid(&found(&runs, &bars)[0])[0], "|Retention|");
        // A line of prose's length.
        let (runs, bars) = stacks(
            [
                (292, "Retention"),
                (240, "Capacity drawn above the retention"),
            ],
            [(0, ""), (0, "")],
        );
        assert_eq!(grid(&found(&runs, &bars)[0])[0], "|Retention|");
        // Further than a column's width right of the last stack.
        let (mut runs, bars) = stacks([(292, "Retention"), (0, "")], [(0, ""), (0, "")]);
        runs.push(run(290, 264, 40, "Capacity"));
        assert_eq!(grid(&found(&runs, &bars)[0])[0], "|Retention|");
        // A number set beside a stack, an axis's.
        let (runs, bars) = stacks([(292, "Retention"), (240, "2.5bn")], [(0, ""), (0, "")]);
        assert_eq!(grid(&found(&runs, &bars)[0])[0], "|Retention|");
        // Two lines level with one segment, not one under the next.
        let (mut runs, bars) = stacks([(292, "Retention"), (210, "Capacity")], [(0, ""), (0, "")]);
        runs.push(run(50, 262, 40, "Note"));
        assert_eq!(grid(&found(&runs, &bars)[0])[0], "|Retention|");
        // A legend's name, level with the other series' segment, names that series alone.
        let (mut runs, mut bars) = stacks([(0, ""), (0, "")], [(0, ""), (0, "")]);
        bars.push(bar(42, 286, 48, 292, rgb(500, 700, 900)));
        runs.push(run(52, 292, 40, "Capacity"));
        assert_eq!(grid(&found(&runs, &bars)[0])[0], "||Capacity");
        // A horizontal stack names none so.
        let (a, b) = (rgb(0, 300, 800), rgb(900, 500, 100));
        let mut bars = Vec::new();
        let mut runs = Vec::new();
        for (k, cat) in ["Men", "Women"].into_iter().enumerate() {
            let y = 100 + 30 * k as i64;
            let split = 220 + 60 * k as i64;
            bars.push(bar(100, y, split, y + 20, a));
            bars.push(bar(split, y, 400, y + 20, b));
            runs.push(run(140, y + 14, 16, ["40", "60"][k]));
            runs.push(run(300, y + 14, 16, ["60", "40"][k]));
            runs.push(run(50, y + 14, 40, cat));
        }
        runs.push(run(410, 144, 30, "Total"));
        assert_eq!(grid(&found(&runs, &bars)[0])[0], "||");
    }

    /// **Wrapped lines are read only where the first lines repeat**: categories whose first lines
    /// differ keep their one line, as before.
    #[test]
    fn categories_read_their_wrapped_lines_only_where_first_lines_repeat() {
        let (runs, bars) = stacks([(292, "Retention"), (240, "Capacity")], [(0, ""), (0, "")]);
        let runs: Vec<TrackRun<'static>> = runs
            .into_iter()
            .enumerate()
            .map(|(i, mut r)| {
                // The second category's first line made "West ".
                if i == 6 {
                    r.text = "West ";
                }
                r
            })
            .collect();
        let t = found(&runs, &bars);
        assert_eq!(grid(&t[0])[1], "North |600m|2.0bn");
    }

    #[test]
    fn a_bar_chart_prints_its_table() {
        let (runs, bars) = four_years(["10", "20", "30", "40"], [25, 50, 75, 100]);
        let t = found(&runs, &bars);
        assert_eq!(t.len(), 1, "{t:?}");
        assert_eq!(
            grid(&t[0]),
            vec!["|Solar", "2020|10", "2021|20", "2022|30", "2023|40"]
        );
        assert_eq!(t[0].rule, ethos_parser_core::TABLE_DETECTION_CHARTS_V3);
        assert!(matches!(
            t[0].check.outcome,
            CheckStatus::NotApplicable { .. }
        ));
        // Every cell holds exactly its runs' text: nothing placed, nothing joined that was not drawn.
        for cell in &t[0].cells {
            let joined: String = cell.run_indices.iter().map(|&i| runs[i].text).collect();
            assert_eq!(cell.text, joined);
        }
    }

    /// **A chart drawn on a filled panel reads its categories** (decision #86): the panel is drawn
    /// round all the bars and is no bar, so a label set on it is on no ink. A strip under the
    /// labels that holds no bars is still ink, and its labels are still no categories.
    #[test]
    fn a_chart_on_a_panel_reads_its_categories() {
        let (runs, mut bars) = four_years(["10", "20", "30", "40"], [25, 50, 75, 100]);
        bars.push(bar(80, 150, 280, 330, rgb(900, 900, 900)));
        let t = found(&runs, &bars);
        assert_eq!(t.len(), 1, "{t:?}");
        assert_eq!(
            grid(&t[0]),
            vec!["|Solar", "2020|10", "2021|20", "2022|30", "2023|40"]
        );

        let (runs, mut bars) = four_years(["10", "20", "30", "40"], [25, 50, 75, 100]);
        bars.push(bar(80, 302, 280, 316, rgb(900, 900, 900)));
        assert!(found(&runs, &bars).is_empty());
    }

    /// **A range of two values is a category** (decision #87): a survey's brackets of firm size
    /// open with a value, and were refused as a value fused to a name.
    #[test]
    fn a_range_of_values_is_a_category() {
        let blue = rgb(0, 300, 800);
        let mut bars = Vec::new();
        let mut runs = vec![run(150, 82, 100, "Partners by firm size")];
        for (k, (cat, v)) in [
            ("Less than $1.00bn", 20),
            ("$1.00bn–$5.00bn", 35),
            ("$5.01bn–$20.00bn", 45),
        ]
        .into_iter()
        .enumerate()
        {
            let y = 100 + 30 * k as i64;
            bars.push(bar(100, y, 100 + 4 * v, y + 20, blue));
            runs.push(run(105 + 4 * v, y + 14, 16, ["20", "35", "45"][k]));
            runs.push(run(10, y + 14, 85, cat));
        }
        let t = found(&runs, &bars);
        assert_eq!(t.len(), 1, "{t:?}");
        assert_eq!(
            grid(&t[0]),
            vec![
                "|Partners by firm size",
                "Less than $1.00bn|20",
                "$1.00bn–$5.00bn|35",
                "$5.01bn–$20.00bn|45"
            ]
        );
    }

    /// **A title set flush left over a chart names its series** (decision #87): it need only be
    /// set over the chart, not across its centre. A line beside the chart, nearer its top, is no
    /// title and hides none — a column of text level with a chart's top was taken as nearest.
    #[test]
    fn a_title_set_flush_left_names_the_series() {
        let solar = vec!["|Solar", "2020|10", "2021|20", "2022|30", "2023|40"];
        let (mut runs, bars) = four_years(["10", "20", "30", "40"], [25, 50, 75, 100]);
        runs[0] = run(100, 182, 30, "Solar");
        assert_eq!(grid(&found(&runs, &bars)[0]), solar);
        for x in [40, 260] {
            runs.truncate(9);
            runs.push(run(x, 186, 30, "Note"));
            assert_eq!(grid(&found(&runs, &bars)[0]), solar, "a line beside at {x}");
        }
    }

    /// Bars with rounded ends, side by side per category, and a legend of dots, one under the
    /// other, each beside its series' name.
    fn rounded_pairs() -> (Vec<TrackRun<'static>>, Vec<Bar>, Vec<Bar>) {
        let (mut runs, mut bars) = (Vec::new(), Vec::new());
        let (a, b) = (rgb(0, 300, 800), rgb(900, 500, 100));
        for (k, cat) in ["North", "South", "East"].into_iter().enumerate() {
            let x = 100 + 80 * k as i64;
            let (ha, hb) = (30 + 20 * k as i64, 40 + 20 * k as i64);
            bars.push(Bar {
                rounded: true,
                ..bar(x, 300 - ha, x + 30, 300, a)
            });
            bars.push(Bar {
                rounded: true,
                ..bar(x + 30, 300 - hb, x + 60, 300, b)
            });
            runs.push(run(x + 5, 300 - ha - 3, 18, ["11", "15", "19"][k]));
            runs.push(run(x + 35, 300 - hb - 3, 18, ["14", "18", "22"][k]));
            runs.push(run(x + 15, 312, 30, cat));
        }
        let dots = vec![bar(100, 330, 106, 336, a), bar(100, 341, 106, 347, b)];
        runs.push(run(110, 336, 30, "2023"));
        runs.push(run(110, 347, 30, "2024"));
        (runs, bars, dots)
    }

    /// **Rounded bars named by a legend of dots** (decision #88): a producer draws each bar with
    /// its ends rounded and each series' swatch as a dot, and a dot is a swatch as a square is.
    #[test]
    fn rounded_bars_are_named_by_a_legend_of_dots() {
        let (runs, bars, dots) = rounded_pairs();
        let t = detect(1, &runs, &bars, &dots, PAGE, &mut alloc()).expect("detects");
        assert_eq!(t.len(), 1, "{t:?}");
        assert_eq!(
            grid(&t[0]),
            vec!["|2023|2024", "North|11|14", "South|15|18", "East|19|22"]
        );
    }

    /// **A rounded bar is no legend swatch** (decision #88): a bullet drawn as a small rounded bar
    /// of a series' colour, beside a line of a paragraph, would name that series as near as its
    /// legend does, and leave it unnamed.
    #[test]
    fn a_rounded_bullet_is_no_swatch() {
        let (mut runs, mut bars, dots) = rounded_pairs();
        bars.push(Bar {
            rounded: true,
            ..bar(260, 330, 268, 334, rgb(900, 500, 100))
        });
        runs.push(run(272, 336, 60, "Most trust"));
        let t = detect(1, &runs, &bars, &dots, PAGE, &mut alloc()).expect("detects");
        assert_eq!(grid(&t[0])[0], "|2023|2024");
    }

    /// **A name that runs over the next entry's dot names nothing** (decision #88), as one that
    /// runs over a square does: two names set close along a line read as one label.
    #[test]
    fn a_name_running_over_the_next_dot_names_nothing() {
        let (mut runs, bars, mut dots) = rounded_pairs();
        runs.truncate(runs.len() - 2);
        dots[1] = bar(131, 333, 134, 336, rgb(900, 500, 100));
        dots[0] = bar(100, 333, 103, 336, rgb(0, 300, 800));
        runs.push(run(110, 336, 20, "2023"));
        runs.push(run(135, 336, 20, "2024"));
        let t = detect(1, &runs, &bars, &dots, PAGE, &mut alloc()).expect("detects");
        assert_eq!(grid(&t[0])[0], "||");
    }

    #[test]
    fn numbers_against_the_bars_order_are_no_table() {
        // The tallest bar carries the smallest number: whatever these are, they are not its value.
        let (runs, bars) = four_years(["40", "20", "30", "10"], [25, 50, 75, 100]);
        assert!(found(&runs, &bars).is_empty());
    }

    #[test]
    fn bars_mostly_without_numbers_keep_none() {
        // Two numbers over seven bars — a line's labels drawn across them — are not their values.
        let blue = rgb(0, 300, 800);
        let mut runs = Vec::new();
        let mut bars = Vec::new();
        for k in 0..7 {
            let x = 100 + 40 * k;
            bars.push(bar(x, 300 - 20 - 10 * k, x + 30, 300, blue));
            runs.push(run(
                x + 3,
                312,
                24,
                ["a1", "b2", "c3", "d4", "e5", "f6", "g7"][k as usize],
            ));
        }
        runs.push(run(105, 270, 20, "35%"));
        runs.push(run(345, 210, 20, "52%"));
        assert!(found(&runs, &bars).is_empty());
    }

    #[test]
    fn a_number_two_bars_could_read_is_neither_bars() {
        // A wide label over two bars of nearly one height, its centre over both: the order of
        // their lengths cannot tell which it is, so it is neither's.
        let blue = rgb(0, 300, 800);
        let bars = vec![
            bar(100, 205, 120, 300, blue),
            bar(124, 200, 144, 300, blue),
            bar(300, 105, 320, 300, blue),
            bar(324, 100, 344, 300, blue),
        ];
        let runs = vec![
            run(112, 197, 20, "7"),
            run(312, 97, 20, "9"),
            run(105, 312, 6, "A"),
            run(130, 312, 6, "B"),
            run(305, 312, 6, "C"),
            run(330, 312, 6, "D"),
        ];
        assert!(found(&runs, &bars).is_empty());
    }

    /// Three categories of two horizontal bars 5 points thick, the first series' over the
    /// second's, each `lengths` long from x = 100 with its number just past its end on its lower
    /// edge, and a legend over them. Where the second bar is the longer, its number lies just past
    /// the first's end as well.
    fn thin_pairs(
        values: [(&'static str, &'static str); 3],
        lengths: [(i64, i64); 3],
    ) -> (Vec<TrackRun<'static>>, Vec<Bar>) {
        let (a, b) = (rgb(0, 300, 800), rgb(0, 900, 900));
        let mut runs = vec![run(28, 76, 20, "2024"), run(68, 76, 20, "2022")];
        let mut bars = vec![bar(20, 70, 26, 76, a), bar(60, 70, 66, 76, b)];
        for (r, cat) in ["North", "South", "East"].into_iter().enumerate() {
            let y = 100 + 25 * r as i64;
            let ((u, v), (lu, lv)) = (values[r], lengths[r]);
            bars.push(bar(100, y, 100 + lu, y + 5, a));
            runs.push(run(100 + lu + 2, y + 5, 10, u));
            bars.push(bar(100, y + 5, 100 + lv, y + 10, b));
            runs.push(run(100 + lv + 2, y + 10, 10, v));
            runs.push(run(20, y + 8, 60, cat));
        }
        (runs, bars)
    }

    const THIN: [(i64, i64); 3] = [(40, 48), (60, 66), (50, 56)];

    /// **A number another bar reads alone is not this bar's** (decision #104): each first bar could
    /// read its own number and the longer second's past it, the second reads its own alone, so the
    /// first reads the one left — and both series are read.
    #[test]
    fn a_number_another_bar_reads_alone_is_not_this_bars() {
        let (runs, bars) = thin_pairs([("20", "24"), ("30", "33"), ("25", "28")], THIN);
        let t = found(&runs, &bars);
        assert_eq!(t.len(), 1, "{t:?}");
        assert_eq!(
            grid(&t[0]),
            vec!["|2024|2022", "North|20|24", "South|30|33", "East|25|28"]
        );
    }

    /// Decision #104: where the numbers left to the first bars go against their lengths, the chart
    /// is read with none set aside — the second series alone.
    #[test]
    fn a_chart_refused_with_numbers_set_aside_reads_without() {
        let (runs, bars) = thin_pairs([("50", "24"), ("10", "33"), ("25", "28")], THIN);
        let t = found(&runs, &bars);
        assert_eq!(t.len(), 1, "{t:?}");
        assert_eq!(
            grid(&t[0]),
            vec!["|2022", "North|24", "South|33", "East|28"]
        );
    }

    /// Decision #104: a segment that could read two numbers or more sets aside each that just one
    /// other segment reads alone, and reads the one left — nothing where none or two are left; a
    /// number two segments read alone is set aside from neither, and a segment reading one keeps it.
    #[test]
    fn a_segment_sets_aside_a_number_one_other_reads_alone() {
        let read = |picks: &[&[usize]], aside: bool| -> Vec<(usize, usize)> {
            let segments = picks
                .iter()
                .enumerate()
                .map(|(c, p)| ((0, c), p.iter().map(|&k| (k, false)).collect(), 100))
                .collect();
            seated(segments, aside, None)
                .into_iter()
                .map(|(cell, k, _)| (cell.1, k))
                .collect()
        };
        assert_eq!(read(&[&[7], &[7, 8]], true), [(0, 7), (1, 8)]);
        assert_eq!(read(&[&[7], &[7, 8]], false), [(0, 7)]);
        assert_eq!(read(&[&[7], &[8], &[7, 8]], true), [(0, 7), (1, 8)]);
        assert_eq!(read(&[&[7], &[7, 8, 9]], true), [(0, 7)]);
        assert_eq!(read(&[&[7], &[7], &[7, 8]], true), [(0, 7), (1, 7)]);
        assert_eq!(read(&[&[7, 8], &[7, 8]], true), []);
    }

    /// Decision #107: a segment left a number set on it and one past its end takes the one asked
    /// for — after the numbers other segments read alone are set aside, never before — and neither
    /// where none is asked for, where both are set alike, or where three are left.
    #[test]
    fn a_segment_takes_the_number_on_it_or_past_its_end_as_asked() {
        let read = |picks: &[&[(usize, bool)]], prefer: Option<bool>| -> Vec<(usize, usize)> {
            let segments = picks
                .iter()
                .enumerate()
                .map(|(c, p)| ((0, c), p.to_vec(), 100))
                .collect();
            seated(segments, true, prefer)
                .into_iter()
                .map(|(cell, k, _)| (cell.1, k))
                .collect()
        };
        let both: &[&[(usize, bool)]] = &[&[(7, true), (8, false)]];
        assert_eq!(read(both, Some(true)), [(0, 7)]);
        assert_eq!(read(both, Some(false)), [(0, 8)]);
        assert_eq!(read(both, None), []);
        assert_eq!(read(&[&[(7, true), (8, true)]], Some(true)), []);
        assert_eq!(read(&[&[(7, false), (8, false)]], Some(false)), []);
        assert_eq!(
            read(&[&[(7, true), (8, true), (9, false)]], Some(false)),
            []
        );
        assert_eq!(
            read(&[&[(7, false)], &[(7, true), (8, false)]], Some(true)),
            [(0, 7), (1, 8)]
        );
    }

    /// Four bars, each printing `on[k]` on it near its top and `past[k]`, where any, just over it:
    /// the rows they read — `None` where the chart reads no table.
    fn on_and_past(on: [&'static str; 4], past: [&'static str; 4]) -> Option<Vec<String>> {
        let heights = [25, 50, 75, 100];
        let (mut runs, bars) = four_years(on, heights);
        for k in 0..4 {
            let x = 100 + 40 * k as i64;
            runs[1 + 2 * k] = run(x + 5, 300 - heights[k] + 12, 20, on[k]);
            if !past[k].is_empty() {
                runs.push(run(x + 5, 300 - heights[k] - 3, 20, past[k]));
            }
        }
        found(&runs, &bars).first().map(|t| grid(t)[1..].to_vec())
    }

    /// **Of a number on its bar and one past its end, the one whose reading stands** (decision
    /// #107): bars printing their values on them and their changes over them read their values,
    /// the changes going against the bars' order; bars printing ranks on them read the values past
    /// their ends; where both agree with the order — a line's numbers set on the bars it crosses —
    /// neither is read.
    #[test]
    fn of_a_number_on_its_bar_and_one_past_its_end_the_one_whose_reading_stands() {
        let rows = |v: [&str; 4]| -> Option<Vec<String>> {
            Some(
                ["2020", "2021", "2022", "2023"]
                    .iter()
                    .zip(v)
                    .map(|(y, v)| format!("{y}|{v}"))
                    .collect(),
            )
        };
        assert_eq!(
            on_and_past(["10", "20", "30", "40"], ["+9%", "+7%", "+5%", "+3%"]),
            rows(["10", "20", "30", "40"])
        );
        assert_eq!(
            on_and_past(["3", "1", "4", "2"], ["10", "20", "30", "40"]),
            rows(["10", "20", "30", "40"])
        );
        assert_eq!(
            on_and_past(["13%", "18%", "19%", "21%"], ["10", "20", "30", "40"]),
            None
        );
    }

    /// Decision #107: where neither of a bar's two numbers agrees with the bars' order, the chart
    /// reads as before — that bar reading neither, the others read.
    #[test]
    fn a_bar_whose_two_numbers_both_go_against_the_order_reads_neither() {
        assert_eq!(
            on_and_past(["50", "20", "30", "40"], ["99", "", "", ""]),
            Some(vec![
                "2021|20".to_string(),
                "2022|30".to_string(),
                "2023|40".to_string()
            ])
        );
    }

    #[test]
    fn bars_of_one_length_are_shading() {
        // Rows shaded one length, a number in each: a table's banding, not a chart's bars.
        let grey = rgb(900, 900, 900);
        let bars: Vec<Bar> = (0..4)
            .map(|k| bar(100, 100 + 20 * k, 400, 115 + 20 * k, grey))
            .collect();
        let mut runs: Vec<TrackRun<'static>> = (0..4)
            .map(|k| {
                run(
                    60,
                    112 + 20 * k as i64,
                    30,
                    ["Row", "Rows", "Rowx", "Rowy"][k],
                )
            })
            .collect();
        runs.extend((0..4).map(|k| run(150, 112 + 20 * k as i64, 14, ["12", "34", "56", "78"][k])));
        assert!(found(&runs, &bars).is_empty());
    }

    #[test]
    fn side_by_side_bars_are_named_by_their_legend() {
        let (a, b) = (rgb(0, 300, 800), rgb(900, 500, 100));
        let mut bars = Vec::new();
        let mut runs = Vec::new();
        for (k, cat) in ["North", "South", "East"].into_iter().enumerate() {
            let x = 100 + 80 * k as i64;
            let (ha, hb) = (30 + 20 * k as i64, 40 + 20 * k as i64);
            bars.push(bar(x, 300 - ha, x + 30, 300, a));
            bars.push(bar(x + 30, 300 - hb, x + 60, 300, b));
            runs.push(run(x + 5, 300 - ha - 3, 18, ["11", "15", "19"][k]));
            runs.push(run(x + 35, 300 - hb - 3, 18, ["14", "18", "22"][k]));
            runs.push(run(x + 15, 312, 30, cat));
        }
        bars.push(bar(100, 330, 106, 336, a));
        runs.push(run(110, 336, 30, "2023"));
        bars.push(bar(200, 330, 206, 336, b));
        runs.push(run(210, 336, 30, "2024"));
        let t = found(&runs, &bars);
        assert_eq!(t.len(), 1, "{t:?}");
        assert_eq!(
            grid(&t[0]),
            vec!["|2023|2024", "North|11|14", "South|15|18", "East|19|22"]
        );
    }

    /// A chart's own bar is no swatch, however small: a note set beside the last one names no
    /// series, and the legend still names both.
    #[test]
    fn a_note_beside_a_small_bar_names_no_series() {
        let (a, b) = (rgb(0, 300, 800), rgb(900, 500, 100));
        let mut bars = Vec::new();
        let mut runs = Vec::new();
        for (k, cat) in ["North", "South", "East"].into_iter().enumerate() {
            let x = 100 + 80 * k as i64;
            let (ha, hb) = (10 + 5 * k as i64, 12 + 5 * k as i64);
            bars.push(bar(x, 300 - ha, x + 20, 300, a));
            bars.push(bar(x + 20, 300 - hb, x + 40, 300, b));
            runs.push(run(x + 3, 300 - ha - 3, 14, ["11", "15", "19"][k]));
            runs.push(run(x + 23, 300 - hb - 3, 14, ["14", "18", "22"][k]));
            runs.push(run(x + 5, 312, 30, cat));
        }
        runs.push(run(301, 293, 12, "est."));
        bars.push(bar(100, 330, 106, 336, a));
        runs.push(run(110, 336, 30, "2023"));
        bars.push(bar(200, 330, 206, 336, b));
        runs.push(run(210, 336, 30, "2024"));
        let t = found(&runs, &bars);
        assert_eq!(t.len(), 1, "{t:?}");
        assert_eq!(
            grid(&t[0]),
            vec!["|2023|2024", "North|11|14", "South|15|18", "East|19|22"]
        );
    }

    /// Decision #105: a legend's swatch painted a few thousandths off its bars' colour names them
    /// — five in each component, not six.
    #[test]
    fn a_swatch_a_few_thousandths_off_names_its_bars() {
        let header = |off: i32| {
            let (a, b) = (rgb(0, 300, 800), rgb(900, 500, 100));
            let mut bars = Vec::new();
            let mut runs = Vec::new();
            for (k, cat) in ["North", "South", "East"].into_iter().enumerate() {
                let x = 100 + 80 * k as i64;
                let (ha, hb) = (30 + 20 * k as i64, 40 + 20 * k as i64);
                bars.push(bar(x, 300 - ha, x + 30, 300, a));
                bars.push(bar(x + 30, 300 - hb, x + 60, 300, b));
                runs.push(run(x + 5, 300 - ha - 3, 18, ["11", "15", "19"][k]));
                runs.push(run(x + 35, 300 - hb - 3, 18, ["14", "18", "22"][k]));
                runs.push(run(x + 15, 312, 30, cat));
            }
            bars.push(bar(100, 330, 106, 336, rgb(off, 300 - off, 800 + off)));
            runs.push(run(110, 336, 30, "2023"));
            bars.push(bar(200, 330, 206, 336, rgb(900 - off, 500 + off, 100)));
            runs.push(run(210, 336, 30, "2024"));
            grid(&found(&runs, &bars)[0])[0].clone()
        };
        assert_eq!(header(5), "|2023|2024");
        assert_eq!(header(6), "||");
    }

    #[test]
    fn a_legend_nearer_other_bars_of_its_colour_names_nothing_here() {
        // The swatch sits under a block of the same blue that is no chart of its own: it is that
        // block's legend, not this chart's.
        let (mut runs, mut bars) = four_years(["10", "20", "30", "40"], [25, 50, 75, 100]);
        runs.remove(0); // no title
        let blue = rgb(0, 300, 800);
        bars.push(bar(265, 280, 285, 320, blue));
        bars.push(bar(270, 330, 276, 336, blue));
        runs.push(run(280, 336, 40, "Imports"));
        let t = found(&runs, &bars);
        assert_eq!(t.len(), 1, "{t:?}");
        assert_eq!(grid(&t[0])[0], "|", "no name for this chart's colour");
    }

    /// North, South and East, two series side by side in each — values over the bars, the
    /// category under the group, a legend for `a` and `b` below — with each group's colours given,
    /// `None` for a bar left out, `inside` points between a group's bars and `step` between groups.
    fn pairs(
        colours: [[Option<Fill>; 2]; 3],
        inside: i64,
        step: i64,
    ) -> (Vec<TrackRun<'static>>, Vec<Bar>) {
        let (a, b) = (rgb(0, 300, 800), rgb(900, 500, 100));
        let values = [["11", "14"], ["15", "18"], ["19", "22"]];
        let mut bars = Vec::new();
        let mut runs = Vec::new();
        for (k, cat) in ["North", "South", "East"].into_iter().enumerate() {
            let x = 100 + step * k as i64;
            for (s, colour) in colours[k].iter().enumerate() {
                let Some(colour) = colour else { continue };
                let h = 30 + 20 * k as i64 + 10 * s as i64;
                let x0 = x + s as i64 * (30 + inside);
                bars.push(bar(x0, 300 - h, x0 + 30, 300, *colour));
                runs.push(run(x0 + 5, 300 - h - 3, 18, values[k][s]));
            }
            runs.push(run(x + 15 + inside / 2, 312, 30, cat));
        }
        bars.push(bar(100, 330, 106, 336, a));
        runs.push(run(110, 336, 30, "2023"));
        bars.push(bar(200, 330, 206, 336, b));
        runs.push(run(210, 336, 30, "2024"));
        (runs, bars)
    }

    /// **Grouped bars with a bar left out are read from their gaps** (`-v2`): South prints no
    /// 2024 bar, so the colours repeat in no period; the gaps still group the bars, and each bar's
    /// colour names its series.
    #[test]
    fn grouped_bars_with_a_bar_left_out_are_read_from_their_gaps() {
        let (a, b) = (rgb(0, 300, 800), rgb(900, 500, 100));
        let (runs, bars) = pairs(
            [[Some(a), Some(b)], [Some(a), None], [Some(a), Some(b)]],
            0,
            80,
        );
        let t = found(&runs, &bars);
        assert_eq!(t.len(), 1, "{t:?}");
        assert_eq!(
            grid(&t[0]),
            vec!["|2023|2024", "North|11|14", "South|15|", "East|19|22"]
        );
    }

    /// **A group set in colours of its own takes the series of its places** (`-v2`): South's
    /// bars are highlighted in two other colours; a group holding one bar per series reads them by
    /// where they stand.
    #[test]
    fn a_group_in_colours_of_its_own_takes_the_series_of_its_places() {
        let (a, b) = (rgb(0, 300, 800), rgb(900, 500, 100));
        let (c, d) = (rgb(100, 800, 100), rgb(800, 100, 100));
        let (runs, bars) = pairs(
            [[Some(a), Some(b)], [Some(c), Some(d)], [Some(a), Some(b)]],
            0,
            80,
        );
        let t = found(&runs, &bars);
        assert_eq!(t.len(), 1, "{t:?}");
        assert_eq!(
            grid(&t[0]),
            vec!["|2023|2024", "North|11|14", "South|15|18", "East|19|22"]
        );
        // Highlighted in one colour, twice: a group counts once, and its bars take their places.
        let (runs, bars) = pairs(
            [[Some(a), Some(b)], [Some(c), Some(c)], [Some(a), Some(b)]],
            0,
            80,
        );
        assert_eq!(grid(&found(&runs, &bars)[0])[2], "South|15|18");
    }

    /// **Groups read from their gaps refuse what they cannot place** (`-v2`): a group holding two
    /// bars of one series is no chart, nor are groups whose gaps do not stand clearly apart — ten
    /// points inside a group and eighteen between, where thirty between reads.
    #[test]
    fn groups_from_gaps_refuse_what_they_cannot_place() {
        let (a, b) = (rgb(0, 300, 800), rgb(900, 500, 100));
        let (c, d) = (rgb(100, 800, 100), rgb(800, 100, 100));
        let (runs, bars) = pairs(
            [[Some(a), Some(b)], [Some(a), Some(a)], [Some(a), Some(b)]],
            0,
            80,
        );
        assert!(
            found(&runs, &bars).is_empty(),
            "two bars of one series in a group"
        );
        let colours = [[Some(a), Some(b)], [Some(c), Some(d)], [Some(a), Some(b)]];
        let (runs, bars) = pairs(colours, 10, 88);
        assert!(found(&runs, &bars).is_empty(), "gaps of 10 and 18 points");
        let (runs, bars) = pairs(colours, 10, 100);
        assert_eq!(found(&runs, &bars).len(), 1, "gaps of 10 and 30 points");
    }

    /// North, South and East, each two bars `inside` points apart in the given colours — values
    /// over the bars, categories under them — and a legend: a swatch of the first group's first
    /// colour named 2022, then a swatch of each group's second colour in a row, each named by
    /// `names` or, where `None`, the row named once after its last swatch.
    fn keyed(
        colours: [[Fill; 2]; 3],
        inside: i64,
        names: Option<[&'static str; 3]>,
    ) -> (Vec<TrackRun<'static>>, Vec<Bar>) {
        let values = [["11", "14"], ["15", "18"], ["19", "22"]];
        let mut bars = Vec::new();
        let mut runs = Vec::new();
        for (k, cat) in ["North", "South", "East"].into_iter().enumerate() {
            let x = 100 + 80 * k as i64;
            for (s, &colour) in colours[k].iter().enumerate() {
                let h = 30 + 20 * k as i64 + 10 * s as i64;
                let x0 = x + s as i64 * (30 + inside);
                bars.push(bar(x0, 300 - h, x0 + 30, 300, colour));
                runs.push(run(x0 + 5, 300 - h - 3, 18, values[k][s]));
            }
            runs.push(run(x + 15 + inside / 2, 312, 30, cat));
        }
        bars.push(bar(100, 330, 106, 336, colours[0][0]));
        runs.push(run(110, 336, 30, "2022"));
        for (k, group) in colours.iter().enumerate() {
            let x = 200 + 40 * k as i64;
            bars.push(bar(x, 330, x + 6, 336, group[1]));
            if let Some(names) = names {
                runs.push(run(x + 10, 336, 25, names[k]));
            }
        }
        if names.is_none() {
            runs.push(run(290, 336, 30, "2024"));
        }
        (runs, bars)
    }

    /// **Bars coloured by category beside bars of one colour are a series** (decision #107): each
    /// group's grey bar is a series, and its bar in a colour no other group holds is another, named
    /// by the one name its colours' swatches carry — and by none where each swatch names its own.
    #[test]
    fn bars_coloured_by_category_beside_one_colour_are_a_series() {
        let grey = rgb(850, 850, 850);
        let own = [rgb(800, 300, 100), rgb(400, 200, 600), rgb(0, 500, 700)];
        let colours = own.map(|c| [grey, c]);
        let (runs, bars) = keyed(colours, 0, None);
        let t = found(&runs, &bars);
        assert_eq!(t.len(), 1, "{t:?}");
        assert_eq!(
            grid(&t[0]),
            vec!["|2022|2024", "North|11|14", "South|15|18", "East|19|22"]
        );
        let (runs, bars) = keyed(colours, 0, Some(["Coast", "Hills", "Plains"]));
        assert_eq!(grid(&found(&runs, &bars)[0])[0], "|2022|");
        // One name, carried by each swatch's own label.
        let (runs, bars) = keyed(colours, 0, Some(["Coast", "Coast", "Coast"]));
        assert_eq!(grid(&found(&runs, &bars)[0])[0], "|2022|Coast");
    }

    /// Decision #107: a series coloured by category asks its shared colour of every group, and two
    /// bars of each — a group without the grey bar, or without its own, reads nothing.
    #[test]
    fn a_series_coloured_by_category_asks_every_group_for_both_bars() {
        let grey = rgb(850, 850, 850);
        let own = [rgb(800, 300, 100), rgb(400, 200, 600), rgb(0, 500, 700)];
        let green = rgb(100, 800, 100);
        let (runs, bars) = keyed([[grey, own[0]], [green, own[1]], [grey, own[2]]], 0, None);
        assert!(found(&runs, &bars).is_empty(), "South holds no grey bar");
        let (mut runs, mut bars) = keyed(own.map(|c| [grey, c]), 0, None);
        bars.remove(3);
        runs.remove(4);
        assert!(
            found(&runs, &bars).is_empty(),
            "South prints no bar of its own"
        );
    }

    /// Decision #107: only a series whose bars are each a colour of its own is named by its colours'
    /// swatches — a series of one colour with a group highlighted takes no name from the
    /// highlight's swatch.
    #[test]
    fn a_series_of_one_colour_takes_no_name_from_a_highlight_s_swatch() {
        let (a, b) = (rgb(0, 300, 800), rgb(900, 500, 100));
        let (c, d) = (rgb(100, 800, 100), rgb(800, 100, 100));
        let (mut runs, mut bars) = pairs(
            [[Some(a), Some(b)], [Some(c), Some(d)], [Some(a), Some(b)]],
            0,
            80,
        );
        let (swatch, name) = (bars.len() - 2, runs.len() - 2);
        bars[swatch].fill = c;
        runs[name] = run(110, 336, 40, "Highlight");
        let t = found(&runs, &bars);
        assert_eq!(t.len(), 1, "{t:?}");
        assert_eq!(grid(&t[0])[0], "||2024");
    }

    /// **Bars overlapping by a quarter of their width stand side by side** (decision #107): each
    /// group's second bar drawn seven points over its first, of thirty, reads; eight do not.
    #[test]
    fn bars_overlapping_by_a_quarter_stand_side_by_side() {
        let (a, b) = (rgb(0, 300, 800), rgb(900, 500, 100));
        let colours = [[Some(a), Some(b)]; 3];
        let (runs, bars) = pairs(colours, -7, 80);
        let t = found(&runs, &bars);
        assert_eq!(t.len(), 1, "{t:?}");
        assert_eq!(
            grid(&t[0]),
            vec!["|2023|2024", "North|11|14", "South|15|18", "East|19|22"]
        );
        let (runs, bars) = pairs(colours, -8, 80);
        assert!(found(&runs, &bars).is_empty());
    }

    /// **Bars each a colour of its own are one series** (`-v2`): a chart coloured by category,
    /// whose colours key its categories, so the line above names no series. Two bars of two colours
    /// say no such thing.
    #[test]
    fn bars_each_a_colour_of_their_own_are_one_series() {
        let (runs, mut bars) = four_years(["10", "20", "30", "40"], [25, 50, 75, 100]);
        for (k, b) in bars.iter_mut().enumerate() {
            b.fill = rgb(100 * k as i32, 300, 800);
        }
        let t = found(&runs, &bars);
        assert_eq!(t.len(), 1, "{t:?}");
        assert_eq!(
            grid(&t[0]),
            vec!["|", "2020|10", "2021|20", "2022|30", "2023|40"]
        );
        assert!(found(&runs[..5], &bars[..2]).is_empty(), "two bars");
    }

    /// **A legend set beyond the categories names its series** (`-v2`): measured from the chart
    /// and the labels it read, a legend left of long category names is as near as one beside the
    /// bars; measured from the bars alone, it stood too far.
    #[test]
    fn a_legend_beyond_the_categories_names_its_series() {
        let (a, b) = (rgb(0, 300, 800), rgb(900, 500, 100));
        let mut bars = Vec::new();
        let mut runs = Vec::new();
        let cats = [
            "North America region",
            "South America region",
            "Europe and Africa",
        ];
        for (k, cat) in cats.into_iter().enumerate() {
            let y = 100 + 40 * k as i64;
            let (la, lb) = (40 + 20 * k as i64, 50 + 20 * k as i64);
            bars.push(bar(300, y, 300 + la, y + 10, a));
            bars.push(bar(300, y + 10, 300 + lb, y + 20, b));
            runs.push(run(300 + la + 3, y + 8, 18, ["40", "60", "80"][k]));
            runs.push(run(300 + lb + 3, y + 18, 18, ["50", "70", "90"][k]));
            runs.push(run(100, y + 13, 170, cat));
        }
        bars.push(bar(40, 230, 46, 236, a));
        runs.push(run(50, 236, 30, "2023"));
        bars.push(bar(40, 245, 46, 251, b));
        runs.push(run(50, 251, 30, "2024"));
        let t = found(&runs, &bars);
        assert_eq!(t.len(), 1, "{t:?}");
        assert_eq!(
            grid(&t[0]),
            vec![
                "|2023|2024",
                "North America region|40|50",
                "South America region|60|70",
                "Europe and Africa|80|90"
            ]
        );
    }

    #[test]
    fn a_stacked_bar_is_a_row_of_its_segments() {
        let (a, b) = (rgb(0, 300, 800), rgb(900, 500, 100));
        let mut bars = Vec::new();
        let mut runs = Vec::new();
        for (k, cat) in ["Men", "Women"].into_iter().enumerate() {
            let y = 100 + 30 * k as i64;
            let split = 220 + 60 * k as i64; // drawn to scale: 40 and 60 of 100
            bars.push(bar(100, y, split, y + 20, a));
            bars.push(bar(split, y, 400, y + 20, b));
            runs.push(run(140, y + 14, 16, ["40", "60"][k]));
            runs.push(run(300, y + 14, 16, ["60", "40"][k]));
            runs.push(run(50, y + 14, 40, cat));
        }
        bars.push(bar(100, 170, 106, 176, a));
        runs.push(run(110, 176, 30, "Yes"));
        bars.push(bar(200, 170, 206, 176, b));
        runs.push(run(210, 176, 30, "No"));
        let t = found(&runs, &bars);
        assert_eq!(t.len(), 1, "{t:?}");
        assert_eq!(grid(&t[0]), vec!["|Yes|No", "Men|40|60", "Women|60|40"]);
    }

    /// **A progress bar's one numbered series takes the title over it** (`bar-labels-v3`): each
    /// value drawn over a track running on to the full length, only the values printing numbers,
    /// the panel's title above — the track is no column, and the title names the one that is.
    #[test]
    fn a_progress_bar_s_numbers_take_the_title_over_it() {
        let (value, track) = (rgb(0, 300, 800), rgb(850, 850, 850));
        let mut bars = Vec::new();
        let mut runs = vec![run(180, 92, 140, "Organizational framework")];
        for (k, (cat, v)) in [("Portal", 95), ("Officer", 81), ("Links", 75)]
            .into_iter()
            .enumerate()
        {
            let y = 100 + 30 * k as i64;
            let split = 100 + 3 * v;
            bars.push(bar(100, y, split, y + 20, value));
            bars.push(bar(split, y, 400, y + 20, track));
            runs.push(run(140, y + 14, 16, ["95", "81", "75"][k]));
            runs.push(run(40, y + 14, 50, cat));
        }
        let t = found(&runs, &bars);
        assert_eq!(t.len(), 1, "{t:?}");
        assert_eq!(
            grid(&t[0]),
            vec![
                "|Organizational framework",
                "Portal|95",
                "Officer|81",
                "Links|75"
            ]
        );
    }

    #[test]
    fn a_table_s_shaded_cells_are_no_stack() {
        // Each value cell of each row shaded with a rectangle of its own, one grey, touching:
        // rows of a table, not stacked bars.
        let grey = rgb(800, 800, 800);
        let mut bars = Vec::new();
        let mut runs = Vec::new();
        for (k, (a, b)) in [("25.9%", "25.5%"), ("16.8%", "17.0%")]
            .into_iter()
            .enumerate()
        {
            let y = 100 + 36 * k as i64;
            bars.push(bar(430, y, 485, y + 18, grey));
            bars.push(bar(485, y, 540, y + 18, grey));
            runs.push(run(380, y + 13, 40, ["Women", "URM"][k]));
            runs.push(run(440, y + 13, 30, a));
            runs.push(run(495, y + 13, 30, b));
        }
        assert!(found(&runs, &bars).is_empty());
    }

    #[test]
    fn a_line_of_prose_is_no_category() {
        // Bars to the right of a paragraph, its lines level with them: those lines are not the
        // bars' categories.
        let blue = rgb(0, 300, 800);
        let mut bars = Vec::new();
        let mut runs = Vec::new();
        for k in 0..3 {
            let y = 100 + 30 * k as i64;
            bars.push(bar(300, y, 360 + 40 * k as i64, y + 18, blue));
            runs.push(run(
                365 + 40 * k as i64,
                y + 13,
                20,
                ["12", "19", "26"][k as usize],
            ));
            runs.push(run(
                40,
                y + 13,
                255,
                [
                    "and the people we hire every year bring",
                    "skills that make our teams better at what",
                    "they do, which is why we invest in them",
                ][k as usize],
            ));
        }
        assert!(found(&runs, &bars).is_empty());
    }

    #[test]
    fn a_rotated_label_is_not_read() {
        // A run whose box does not start at its origin is set on its side.
        let (mut runs, bars) = four_years(["10", "20", "30", "40"], [25, 50, 75, 100]);
        for r in runs.iter_mut().filter(|r| r.text == "2021") {
            r.rect = r.rect.map(|b| QuantRect {
                x0: b.x0 - 300,
                ..b
            });
        }
        let t = found(&runs, &bars);
        assert_eq!(grid(&t[0]), vec!["|Solar", "2020|10", "2022|30", "2023|40"]);
    }

    #[test]
    fn a_space_drawn_as_a_run_stays_in_its_label() {
        let (mut runs, bars) = four_years(["10", "20", "30", "40"], [25, 50, 75, 100]);
        // `Solar` becomes `Solar PV`, its space a run of its own with no ink to box.
        runs.push(TrackRun {
            x: 18_100,
            y: 18_200,
            em: Some(1000),
            rect: None,
            text: " ",
            claimed: false,
        });
        runs.push(run(184, 182, 14, "PV"));
        let t = found(&runs, &bars);
        assert_eq!(grid(&t[0])[0], "|Solar PV");
    }

    #[test]
    fn numbers_are_read_as_charts_print_them() {
        let v = |s| number(s).map(|v| (v.mantissa, v.scale));
        assert_eq!(v("1,069"), Some((1069, 0)));
        assert_eq!(v("$2.6bn"), Some((26, 1)));
        assert_eq!(v("(9.9%)"), Some((-99, 1)));
        // Decision #90: billions as a pie's slices print them.
        assert_eq!(v("$1,581B"), Some((1581, 0)));
        assert_eq!(v("($60B)"), Some((-60, 0)));
        // Decision #92: compared by their unit's size.
        let n = |t: &str| number(t).expect("a number");
        assert!(n("4.0bn") > n("600m") && n("1,200k") > n("1m") && n("2b") > n("1,999m"));
        assert!(n("999k") < n("1m") && n("999m") < n("1bn"));
        assert_eq!(n("1.5bn").cmp(&n("1,500m")), std::cmp::Ordering::Equal);
        assert!(n("12%") < n("13%") && n("5x") < n("6x"));
        assert_eq!(v("-3"), Some((-3, 0)));
        for no in [
            "0.36670.3264",
            "25 2",
            "12,34",
            "2019/20",
            "Q1",
            "1.2.3",
            "",
        ] {
            assert_eq!(number(no), None, "{no}");
        }
        assert!(is_year("2024") && !is_year("2124") && !is_year("204"));
        assert!(starts_with_value("0.6644 CP") && !starts_with_value("Less than $1.00bn"));
        // A range of two values opens with one and is no value fused to a name; a value before a
        // dash and a name, or a name and a dash before a value, still is.
        assert!(
            !starts_with_value("$1.00bn–$5.00bn") && !starts_with_value("$1.01m-$2.00m (n= 23)")
        );
        assert!(starts_with_value("0.4919–TEC") && starts_with_value("0.6644 CP–2024"));
        assert!(only_years("Revenue (2015-2024)") && !only_years("Figure 1.7 Population"));
        assert!(number("10").unwrap() < number("10.5").unwrap());
    }

    /// The rules as they read every label for each segment, group, swatch and name, and every bar
    /// for each category and name, before [`Reach`] found those near it.
    mod pairwise {
        use super::super::*;

        pub(super) fn picks(
            axis: Axis,
            r: QuantRect,
            c: &Column,
            labels: &[Label],
        ) -> Vec<(usize, bool)> {
            let on = |k: &Label| match axis {
                Axis::Vertical => {
                    r.x0 - k.h / 4 <= k.cx()
                        && k.cx() <= r.x1 + k.h / 4
                        && r.y0 - 3 * k.h / 10 <= k.cy()
                        && k.cy() <= r.y1 + 3 * k.h / 10
                }
                Axis::Horizontal => {
                    r.y0 - k.h / 4 <= k.cy()
                        && k.cy() <= r.y1 + k.h / 4
                        && r.x0 - 3 * k.h / 10 <= k.cx()
                        && k.cx() <= r.x1 + 3 * k.h / 10
                }
            };
            let beyond = |k: &Label| match axis {
                Axis::Vertical => {
                    c.lo - k.h / 4 <= k.cx()
                        && k.cx() <= c.hi + k.h / 4
                        && k.y1 <= c.end + 3 * k.h / 10
                        && 2 * (c.end - k.y1) <= 3 * k.h
                }
                Axis::Horizontal => {
                    c.lo - k.h / 4 <= k.cy()
                        && k.cy() <= c.hi + k.h / 4
                        && k.x0 >= c.end - 3 * k.h / 10
                        && k.x0 - c.end <= 3 * k.h
                }
            };
            let picks: Vec<(usize, bool)> = (0..labels.len())
                .filter(|&k| number(&labels[k].text).is_some())
                .map(|k| (k, on(&labels[k])))
                .filter(|&(k, on)| on || (c.segs.len() == 1 && beyond(&labels[k])))
                .collect();
            picks
        }

        pub(super) fn spaces_within(
            runs: &[TrackRun<'_>],
            labels: &[Label],
        ) -> BTreeMap<usize, usize> {
            (0..runs.len())
                .filter(|&i| {
                    !runs[i].claimed && runs[i].text.trim().is_empty() && !runs[i].text.is_empty()
                })
                .filter_map(|i| {
                    let l = labels.iter().position(|l| {
                        10 * (runs[i].y - l.base).abs() <= 3 * l.h
                            && l.x0 < runs[i].x
                            && runs[i].x < l.x1
                    });
                    l.map(|l| (i, l))
                })
                .collect()
        }

        pub(super) fn beside_swatch(s: QuantRect, labels: &[Label]) -> Vec<usize> {
            let sy = (s.y0 + s.y1).div_euclid(2);
            (0..labels.len())
                .filter(|&k| {
                    let l = &labels[k];
                    0 <= l.x0 - s.x1 && l.x0 - s.x1 <= 2 * l.h && 5 * (l.cy() - sy).abs() <= 3 * l.h
                })
                .collect()
        }

        pub(super) fn next(prev: &Label, x0: i64, labels: &[Label], ink: &[Bar]) -> Option<usize> {
            let next: Vec<usize> = (0..labels.len())
                .filter(|&k| {
                    let l = &labels[k];
                    2 * (l.x0 - x0).abs() <= l.h
                        && -3 * l.h <= 10 * (l.y0 - prev.y1)
                        && 5 * (l.y0 - prev.y1) <= 3 * l.h
                        && l.y0 > prev.y0
                        && !ink.iter().any(|b| {
                            5 * ((b.rect.y0 + b.rect.y1).div_euclid(2) - l.cy()).abs() <= 3 * l.h
                                && 0 <= l.x0 - b.rect.x1
                                && l.x0 - b.rect.x1 <= 2 * l.h
                        })
                })
                .collect();
            match next[..] {
                [k] => Some(k),
                _ => None,
            }
        }

        pub(super) fn wrapped_name(labels: &[Label], first: usize, ink: &[Bar]) -> Vec<usize> {
            let mut out = vec![first];
            while let Some(k) = next(&labels[out[out.len() - 1]], labels[first].x0, labels, ink) {
                assert!(!out.contains(&k));
                out.push(k);
            }
            out
        }

        pub(super) fn between(
            s: QuantRect,
            bars: QuantRect,
            labels: &[Label],
            used: &[usize],
            lines: &[usize],
        ) -> bool {
            let sy = (s.y0 + s.y1).div_euclid(2);
            labels.iter().enumerate().any(|(o, x)| {
                !used.contains(&o)
                    && !lines.contains(&o)
                    && number(&x.text).is_none()
                    && s.y1 < x.cy()
                    && x.cy() < bars.y0
                    && 5 * (x.cy() - sy).abs() > 3 * x.h
                    && x.x1 > bars.x0
                    && x.x0 < bars.x1
            })
        }

        pub(super) fn runs_into(l: &Label, s: &Bar, ink: &[Bar], dots: &[Bar]) -> bool {
            let small = |b: &Bar| b.rect.x1 - b.rect.x0 <= 2500 && b.rect.y1 - b.rect.y0 <= 2500;
            ink.iter().chain(dots).any(|o| {
                o != s
                    && small(o)
                    && 5 * ((o.rect.y0 + o.rect.y1).div_euclid(2) - l.cy()).abs() <= 3 * l.h
                    && l.x0 < (o.rect.x0 + o.rect.x1).div_euclid(2)
                    && (o.rect.x0 + o.rect.x1).div_euclid(2) < l.x1
            })
        }

        pub(super) fn at_base(
            axis: Axis,
            (lo, hi, base): (i64, i64, i64),
            gap: i64,
            labels: &[Label],
        ) -> Vec<usize> {
            match axis {
                Axis::Vertical => (0..labels.len())
                    .filter(|&k| {
                        let l = &labels[k];
                        4 * (lo - l.cx()) <= gap
                            && 4 * (l.cx() - hi) <= gap
                            && l.y0 >= base - 3 * l.h / 10
                            && l.y0 - base <= 8 * l.h
                    })
                    .collect(),
                Axis::Horizontal => (0..labels.len())
                    .filter(|&k| {
                        let l = &labels[k];
                        4 * (lo - l.cy()) <= gap
                            && 4 * (l.cy() - hi) <= gap
                            && 10 * (l.x1 - base) <= 3 * l.h
                            && base - l.x1 <= 15 * l.h
                    })
                    .collect(),
            }
        }

        pub(super) fn on_ink(l: &Label, ink: &[Bar], bars: QuantRect) -> bool {
            let area = i128::from((l.x1 - l.x0).max(1)) * i128::from((l.y1 - l.y0).max(1));
            ink.iter().any(|b| {
                let r = b.rect;
                if r.x0 <= bars.x0 && r.y0 <= bars.y0 && r.x1 >= bars.x1 && r.y1 >= bars.y1 {
                    return false;
                }
                let (w, h) = (
                    l.x1.min(r.x1) - l.x0.max(r.x0),
                    l.y1.min(r.y1) - l.y0.max(r.y0),
                );
                w > 0 && h > 0 && 5 * i128::from(w) * i128::from(h) > area
            })
        }
    }

    /// **A name reads as another where its lines' text, joined by spaces, does**, not where its
    /// lines do: a line of two words reads as two lines of one, and an empty line still adds its
    /// space. The failures this catches: names compared line by line, or a line's space left out.
    #[test]
    fn names_read_alike_where_their_joined_text_does() {
        let names: [&[&str]; 6] = [
            &["w w"],
            &["w", "w"],
            &["ww"],
            &["", "w w"],
            &["w w", ""],
            &["w", "", "w"],
        ];
        let (mut labels, mut firsts) = (Vec::new(), Vec::new());
        for (n, lines) in (0_i64..).zip(names) {
            firsts.push(labels.len());
            for (i, text) in (0_i64..).zip(lines) {
                labels.push(Label {
                    runs: Vec::new(),
                    x0: 10_000 * n,
                    y0: 100 * i,
                    x1: 10_000 * n + 500,
                    y1: 100 * i + 100,
                    h: 100,
                    base: 100 * i,
                    text: (*text).to_string(),
                });
            }
        }
        let mut reach = Reach::of(&labels, &[], &[], &[]);
        for (a, &first) in firsts.iter().enumerate() {
            assert_eq!(
                wrapped_name(&labels, first, &[], &mut reach).len(),
                names[a].len()
            );
            for (b, &other) in firsts.iter().enumerate() {
                let alike = reach.chains.name(first, &labels, &[])
                    == reach.chains.name(other, &labels, &[]);
                assert_eq!(alike, names[a].join(" ") == names[b].join(" "), "{a} {b}");
            }
        }
    }

    /// **A line reads on by its name's left edge**: under a name begun at one edge a line ends it,
    /// and the name it begins, at its own edge, reads on. Asked in both orders, so what is read
    /// under one edge is not taken for the other. The failure this catches: a line's next, or its
    /// name, kept by the line alone.
    #[test]
    fn a_line_reads_on_by_its_names_left_edge() {
        let line = |x0: i64, i: i64, text: &str| Label {
            runs: Vec::new(),
            x0,
            y0: 100 * i,
            x1: x0 + 300,
            y1: 100 * i + 100,
            h: 100,
            base: 100 * i,
            text: text.to_string(),
        };
        let labels = vec![
            line(0, 0, "a"),
            line(40, 1, "b"),
            line(90, 2, "c"),
            line(10_000, 0, "a b"),
            line(20_000, 0, "b c"),
        ];
        for order in [[0, 1], [1, 0]] {
            let mut reach = Reach::of(&labels, &[], &[], &[]);
            for first in order {
                let lines = wrapped_name(&labels, first, &[], &mut reach);
                assert_eq!(lines, [[0, 1], [1, 2]][first], "{order:?}");
            }
            let mut reach = Reach::of(&labels, &[], &[], &[]);
            for first in order {
                let name = reach.chains.name(first, &labels, &[]);
                assert_eq!(
                    name,
                    reach.chains.name(3 + first, &labels, &[]),
                    "{order:?}"
                );
            }
        }
    }

    /// **A bar ends a name where its middle is level with the next line's give or take 3/5 of
    /// that line's height**, edges included: 3/5 above or below, and not a unit further. The
    /// failure this catches: the bars read short of either edge.
    #[test]
    fn a_bar_level_with_a_line_to_3_5_of_its_height_ends_the_name() {
        let line = |i: i64| Label {
            runs: Vec::new(),
            x0: 0,
            y0: 100 * i,
            x1: 300,
            y1: 100 * i + 100,
            h: 100,
            base: 100 * i,
            text: "w".to_string(),
        };
        let labels = vec![line(0), line(1)];
        // The second line's middle is 150, and 3/5 of its height 60.
        for (middle, ends) in [(90, true), (89, false), (210, true), (211, false)] {
            let ink = vec![Bar {
                rect: QuantRect {
                    x0: -300,
                    y0: middle - 10,
                    x1: 0,
                    y1: middle + 10,
                },
                fill: Fill::BLACK,
                rounded: false,
            }];
            let mut reach = Reach::of(&labels, &ink, &[], &[]);
            let lines = wrapped_name(&labels, 0, &ink, &mut reach);
            assert_eq!(lines.len(), if ends { 1 } else { 2 }, "{middle}");
        }
    }

    /// **Two lines that read on to one are each a name of their own** (decision #88): the one
    /// below and the lines after it are lines of both, and neither is a line of the other, though
    /// both names end at one line. The failure this catches: a line taken for another's where
    /// their names end alike.
    #[test]
    fn two_lines_reading_on_to_one_are_told_apart() {
        let line = |y0: i64, y1: i64| Label {
            runs: Vec::new(),
            x0: 0,
            y0,
            x1: 300,
            y1,
            h: y1 - y0,
            base: y0,
            text: "w".to_string(),
        };
        // The second starts too far above the first's foot to follow it; the third follows both.
        let labels = vec![line(0, 100), line(10, 105), line(110, 210), line(220, 320)];
        for order in [[0, 1], [1, 0]] {
            let mut reach = Reach::of(&labels, &[], &[], &[]);
            for first in order {
                assert_eq!(wrapped_name(&labels, first, &[], &mut reach), [first, 2, 3]);
            }
            for (first, o, holds) in [(0, 1, false), (1, 0, false), (0, 2, true), (1, 3, true)] {
                assert_eq!(
                    reach.chains.holds(first, o, &labels, &[]),
                    holds,
                    "{order:?} {o}"
                );
            }
        }
    }

    /// Swatches asked whether text stands between them and `bars`, from the bars up with one
    /// [`Below`], and again from the top down with another, and with next to no step kept, each as
    /// reading every label for it alone did.
    fn ask_from_the_bars_up(
        swatches: &[(QuantRect, usize)],
        bars: QuantRect,
        labels: &[Label],
        held: &[usize],
        ink: &[Bar],
    ) -> Vec<bool> {
        let kept = Held {
            own: held,
            taken: &[],
        };
        let mut up: Vec<usize> = (0..swatches.len()).collect();
        up.sort_by_key(|&j| (std::cmp::Reverse(swatches[j].0.y1), swatches[j].1));
        let down: Vec<usize> = up.iter().rev().copied().collect();
        let mut out = vec![false; swatches.len()];
        for (order, most) in [(down, None), (up.clone(), Some(3)), (up, None)] {
            let mut reach = Reach::of(labels, ink, &[], &[]);
            reach.chains.most = most.unwrap_or(reach.chains.most);
            let mut below = Below::default();
            for j in order {
                let (s, first) = swatches[j];
                out[j] = between(s, bars, labels, kept, (first, ink), &mut reach, &mut below);
                let lines = pairwise::wrapped_name(labels, first, ink);
                let alone = pairwise::between(s, bars, labels, held, &lines);
                assert_eq!(out[j], alone, "swatch {j} {s:?} name {first}");
                assert!(reach.chains.steps.0.len() <= reach.chains.most);
            }
        }
        out
    }

    /// Every two labels' names read alike where the two's lines, each read from every label, have
    /// one text, and the names' text is no longer than it may be and two names more.
    fn names_read_alike(labels: &[Label], ink: &[Bar], reach: &mut Reach) {
        let texts: Vec<String> = (0..labels.len())
            .map(|first| {
                let read = pairwise::wrapped_name(labels, first, ink);
                let text: Vec<&str> = read.iter().map(|&k| &labels[k].text[..]).collect();
                text.join(" ")
            })
            .collect();
        let long = texts.iter().map(String::len).max().unwrap_or(0);
        for first in (0..labels.len()).rev() {
            for other in 0..labels.len() {
                let alike = reach.chains.alike([first, other].into_iter(), labels, ink);
                assert_eq!(alike, texts[first] == texts[other], "{first} {other}");
                let most = reach.chains.most_text + 2 * long;
                assert!(reach.chains.text.len() <= most, "{first} {other}");
            }
        }
    }

    /// A line of a name, or a label, of height 100 from `y0`, `x0` to `x1`.
    fn line_at(x0: i64, y0: i64, x1: i64) -> Label {
        Label {
            runs: Vec::new(),
            x0,
            y0,
            x1,
            y1: y0 + 100,
            h: 100,
            base: y0 + 80,
            text: "w".to_string(),
        }
    }

    /// **A column of names over its chart is read from the bars up** (review): ten lines, one
    /// name, beside swatches at its first, fourth and seventh lines. Clear, each swatch reads only
    /// the lines down to the one below; a label whose middle is the lowest swatch's foot stands
    /// between the two above and the bars, and so does one level with the lowest, below its foot.
    /// The failures this catches: the lines read down to a swatch below stopping short of its
    /// foot, and the labels level with it never asked again.
    #[test]
    fn a_column_of_names_over_its_chart_is_read_from_the_bars_up() {
        for at in [0, (1 << 53) + 2] {
            let bars = QuantRect {
                x0: at,
                y0: at + 5000,
                x1: at + 4000,
                y1: at + 8000,
            };
            let column = || -> Vec<Label> {
                (0..10)
                    .map(|i| line_at(at + 1000, at + 2000 + 100 * i, at + 1400))
                    .collect()
            };
            let swatch = |i: i64| QuantRect {
                x0: at + 800,
                y0: at + 2000 + 100 * i + 30,
                x1: at + 860,
                y1: at + 2000 + 100 * i + 70,
            };
            let swatches = [(swatch(0), 0), (swatch(3), 3), (swatch(6), 6)];
            let foot = swatch(6).y1;
            assert_eq!(
                ask_from_the_bars_up(&swatches, bars, &column(), &[], &[]),
                [false, false, false]
            );
            // Its middle at the lowest swatch's foot: under the two above it, not under that one.
            let mut labels = column();
            labels.push(line_at(at + 2500, foot - 50, at + 2900));
            assert_eq!(
                ask_from_the_bars_up(&swatches, bars, &labels, &[], &[]),
                [true, true, false]
            );
            // Held, it stands nowhere.
            assert_eq!(
                ask_from_the_bars_up(&swatches, bars, &labels, &[10], &[]),
                [false, false, false]
            );
            // Level with the lowest swatch, a quantum under its foot.
            let mut labels = column();
            labels.push(line_at(at + 2500, foot + 1 - 50, at + 2900));
            assert_eq!(
                ask_from_the_bars_up(&swatches, bars, &labels, &[], &[]),
                [true, true, false]
            );
            // Short, its middle at the lowest swatch's foot, so level with none: past `2^53` the
            // foot plus one rounds to the foot, and the label is read for that swatch too.
            let mut labels = column();
            let mut short = line_at(at + 2500, foot - 15, at + 2900);
            short.y1 = foot + 15;
            short.h = 30;
            labels.push(short);
            assert_eq!(
                ask_from_the_bars_up(&swatches, bars, &labels, &[], &[]),
                [true, true, false]
            );
        }
    }

    /// **No more labels are kept level with swatches than the page has** (review): a row of names
    /// reading on to one tall line under them, with tall labels level with every swatch, each
    /// swatch beside its name and clear, keeps the labels level with one, and each answers as
    /// reading every label for it alone did.
    #[test]
    fn swatches_keep_no_more_labels_level_with_them_than_the_page_has() {
        let bars = QuantRect {
            x0: 0,
            y0: 5000,
            x1: 4000,
            y1: 8000,
        };
        // Each ten swatches a quantum above the last ten.
        let swatch = |first: usize| {
            let up = i64::try_from(first / 10).expect("small");
            QuantRect {
                x0: 800,
                y0: 2030 - up,
                x1: 860,
                y1: 2070 - up,
            }
        };
        let held = Held {
            own: &[],
            taken: &[],
        };
        let ink: Vec<Bar> = Vec::new();
        for (names, level) in [(50, 100), (100, 200)] {
            let mut labels: Vec<Label> = (0..names)
                .map(|i| line_at(1000 + i as i64, 2000, 1400))
                .collect();
            let tall = |x0: i64, y0: i64| {
                let mut l = line_at(x0, y0, x0 + 400);
                l.y1 = y0 + 400;
                l.h = 400;
                l
            };
            labels.push(tall(1000, 2300));
            labels.extend((0..level).map(|_| tall(3000, 1950)));
            let mut reach = Reach::of(&labels, &ink, &[], &[]);
            assert_eq!(wrapped_name(&labels, 7, &ink, &mut reach), [7, names]);
            let mut reach = Reach::of(&labels, &ink, &[], &[]);
            let mut below = Below::default();
            for first in 0..names {
                let s = swatch(first);
                assert!(!between(
                    s,
                    bars,
                    &labels,
                    held,
                    (first, &ink),
                    &mut reach,
                    &mut below
                ));
                let lines = pairwise::wrapped_name(&labels, first, &ink);
                assert!(!pairwise::between(s, bars, &labels, &[], &lines));
            }
            let kept: usize = below.clear.0.values().map(|(_, c)| c.level.len()).sum();
            assert_eq!((kept, below.kept), (level, level));
            let foot = below.clear.get((), 1000).map(|(c, _)| c.foot);
            assert_eq!(foot, Some(swatch(names - 1).y1), "the last swatch's");
        }
    }

    /// **A column of names at as many left edges is read once** (review): 300 lines, each a name
    /// beside its swatch, its left edge one of 50 a quantum apart or one of 300 on a slant, so a
    /// name ends where a line stands half its height off. Each swatch answers as reading every
    /// label for it alone did, and no more steps and names are kept than a few for each line,
    /// where one kept for each edge was 7,500 and more.
    #[test]
    fn a_column_of_names_at_many_left_edges_is_read_once() {
        let bars = QuantRect {
            x0: 0,
            y0: 40_000,
            x1: 4000,
            y1: 80_000,
        };
        let held = Held {
            own: &[],
            taken: &[],
        };
        for (slant, clear) in [(false, 300), (true, 51)] {
            let labels: Vec<Label> = (0..300)
                .map(|i| line_at(1000 + if slant { i } else { 7 * i % 50 }, 100 * i, 1400))
                .collect();
            let mut reach = Reach::of(&labels, &[], &[], &[]);
            let mut below = Below::default();
            let mut count = 0;
            for first in (0..labels.len()).rev() {
                let l = &labels[first];
                let s = QuantRect {
                    x0: l.x0 - 100,
                    y0: l.y0 + 30,
                    x1: l.x0 - 40,
                    y1: l.y0 + 70,
                };
                let lines = pairwise::wrapped_name(&labels, first, &[]);
                let stands = between(s, bars, &labels, held, (first, &[]), &mut reach, &mut below);
                assert_eq!(
                    stands,
                    pairwise::between(s, bars, &labels, &[], &lines),
                    "{first}"
                );
                count += usize::from(!stands);
                reach.chains.name(first, &labels, &[]);
            }
            assert_eq!(count, clear);
            let kept = (reach.chains.steps.0.len(), reach.chains.names.0.len());
            assert!(kept.0 <= 1500, "{slant} {kept:?}");
            assert!(slant || kept.1 == 300, "{kept:?}");
        }
    }

    /// **What is read on from a line holds under every left edge it is kept with** (review): lines
    /// from 1 to 20 quanta tall, set a few quanta apart each way, so several or none follow a line
    /// and a quantum of left edge tells them apart, some with a bar just left; on some pages past
    /// `2^53`. From every line, under every left edge a name through it may have, 1, 2 and 4 lines
    /// on are the lines reading every label finds, and so they are, by the same lines, under each
    /// edge the answer is kept with; the next line is another just past the least and greatest.
    /// Every name asked of the same records, as many or only five kept, is its own lines' text.
    /// The failures this catches: an answer kept under an edge where another line stands, or where
    /// the line read does not.
    #[test]
    fn a_line_reads_on_alike_under_every_left_edge_kept() {
        let mut seed = 0x9e37_79b9_7f4a_7c15_u64;
        let mut next = |bound: i64| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            i64::try_from(seed % u64::try_from(bound).expect("positive")).expect("small")
        };
        let (mut one, mut none, mut cut) = (0, 0, 0);
        for round in 0..150 {
            let at = if round % 4 == 3 { (1 << 53) + 2 } else { 0 };
            let heights = [1, 2, 3, 7, 12, 20];
            let labels: Vec<Label> = (0..8 + next(25))
                .map(|_| {
                    let h = heights[usize::try_from(next(6)).expect("small")];
                    let mut l = line_at(at + next(16), at + next(70), at + 40);
                    l.y1 = l.y0 + h;
                    l.h = h;
                    l.text = ["a", "b"][usize::try_from(next(2)).expect("small")].to_string();
                    l
                })
                .collect();
            let ink: Vec<Bar> = (0..next(4))
                .map(|_| {
                    let (x1, y0) = (at + next(16), at + next(80));
                    Bar {
                        rect: QuantRect {
                            x0: x1 - 5,
                            y0,
                            x1,
                            y1: y0 + 4,
                        },
                        fill: Fill::BLACK,
                        rounded: false,
                    }
                })
                .collect();
            let on = |u: usize, x0: i64, lines: usize| {
                let mut read = vec![u];
                while read.len() <= lines {
                    match pairwise::next(&labels[read[read.len() - 1]], x0, &labels, &ink) {
                        Some(k) => read.push(k),
                        None => break,
                    }
                }
                read
            };
            let mut reach = Reach::of(&labels, &ink, &[], &[]);
            if round % 2 == 1 {
                (reach.chains.most, reach.chains.most_text) = (5, 8);
            }
            names_read_alike(&labels, &ink, &mut reach);
            for u in 0..labels.len() {
                let of = Edges::of(&labels[u]);
                for x0 in of.lo..=of.hi {
                    for j in 0..3 {
                        let (to, edges) = reach.chains.step(u, x0, j, &labels, &ink);
                        let read = on(u, x0, 1 << j);
                        let last = (read.len() > 1 << j).then(|| read[read.len() - 1]);
                        assert_eq!(to, last, "{u} {x0} {j}");
                        assert!(edges.has(x0));
                        for x in edges.lo..=edges.hi {
                            assert_eq!(on(u, x, 1 << j), read, "{u} {x0} {j} {edges:?} {x}");
                        }
                        if j == 0 && to.is_some() {
                            for x in [edges.lo - 1, edges.hi + 1] {
                                assert_ne!(on(u, x, 1), read, "{u} {x0} {edges:?}");
                            }
                            let whole = Edges::of(&labels[read[1]]);
                            cut += usize::from(edges != whole);
                            one += 1;
                        }
                        none += usize::from(j == 0 && to.is_none());
                    }
                }
            }
        }
        assert!(one > 2000 && none > 2000 && cut > 500, "{one} {none} {cut}");
    }

    /// A label of height `h` from `y0`, its left edge at `x0`.
    fn of_height(x0: i64, y0: i64, h: i64, text: &str) -> Label {
        let mut l = line_at(x0, y0, x0 + 400);
        (l.y1, l.h, l.text) = (y0 + h, h, text.to_string());
        l
    }

    /// **A column whose names read on by two ways is read once for each** (review): 24 names a
    /// quantum apart by turns, the last six after two lines half a line apart, one that only the
    /// names at the lesser edge read on to and one that only the others do, and both to the line
    /// under them. Where the two are numbers every swatch is clear, and the last of each way's is
    /// lent to the next; where one is a word it stands between the bars and every swatch above it
    /// whose name reads on by the other. Each name's text is its own way's. The failures this
    /// catches: what was read by one way dropped at each name of the other, or lent to it.
    #[test]
    fn a_column_read_on_by_two_ways_is_read_once_for_each() {
        let bars = QuantRect {
            x0: 0,
            y0: 5000,
            x1: 4000,
            y1: 8000,
        };
        for (text, stand) in [("7", 0), ("w", 9)] {
            let line = |i: i64, y: i64| of_height(1000 + i % 2, y + 100 * i, 100, "w");
            let mut labels: Vec<Label> = (0..18).map(|i| line(i, 0)).collect();
            labels.extend((18..24).map(|i| line(i, 125)));
            labels.push(of_height(950, 1800, 100, text));
            labels.push(of_height(1051, 1850, 100, "8"));
            let swatches: Vec<(QuantRect, usize)> = (0..24)
                .map(|k| {
                    let l = &labels[k];
                    let s = QuantRect {
                        x0: 800,
                        y0: l.y0 + 30,
                        x1: 860,
                        y1: l.y0 + 70,
                    };
                    (s, k)
                })
                .collect();
            let out = ask_from_the_bars_up(&swatches, bars, &labels, &[], &[]);
            let stood: Vec<usize> = (0..24).filter(|&k| out[k]).collect();
            let others: Vec<usize> = (0..18).filter(|k| stand > 0 && k % 2 == 1).collect();
            assert_eq!((stood.len(), &stood), (stand, &others));
            let held = Held {
                own: &[],
                taken: &[],
            };
            let mut reach = Reach::of(&labels, &[], &[], &[]);
            let mut below = Below::default();
            for &(s, first) in swatches.iter().rev() {
                between(s, bars, &labels, held, (first, &[]), &mut reach, &mut below);
            }
            let lent = |x0: i64| below.clear.get((), x0).map(|(c, _)| c.foot);
            assert_eq!(lent(1000), Some(70), "the top name's");
            assert_eq!(lent(1001).is_some_and(|foot| foot == 170), stand == 0);
            names_read_alike(&labels, &[], &mut reach);
        }
    }

    /// **A line of a name level with the swatch below is one of the lines lent on** (review): three
    /// names read on to one line, the lowest from a word level with its swatch, the next by that
    /// word and the topmost past it, by a number. The word stands between the topmost swatch and
    /// the bars, and is lent to it once it is under the swatch between them.
    #[test]
    fn a_line_level_with_a_swatch_is_lent_on() {
        let bars = QuantRect {
            x0: 0,
            y0: 5000,
            x1: 4000,
            y1: 8000,
        };
        let labels = [
            of_height(1001, 1000, 100, "w"),
            of_height(1000, 1100, 100, "12"),
            of_height(950, 1200, 100, "w"),
            of_height(1051, 1250, 100, "13"),
            of_height(1000, 1325, 100, "w"),
        ];
        let beside = |y0: i64, y1: i64| QuantRect {
            x0: 800,
            y0,
            x1: 860,
            y1,
        };
        for (k, lines) in [(0, vec![0, 1, 3, 4]), (1, vec![1, 2, 4]), (2, vec![2, 4])] {
            let mut reach = Reach::of(&labels, &[], &[], &[]);
            // A number is a line of the name all the same.
            let read = pairwise::wrapped_name(&labels, k, &[]);
            assert_eq!(wrapped_name(&labels, k, &[], &mut reach), read);
            assert_eq!(read, lines);
        }
        let swatches = [
            (beside(1030, 1070), 0),
            (beside(1130, 1170), 1),
            (beside(1205, 1240), 2),
        ];
        assert_eq!(
            ask_from_the_bars_up(&swatches, bars, &labels, &[], &[]),
            [true, false, false]
        );
    }

    /// **Names read on by many ways keep no more labels level with their swatches than the page
    /// has** (review): 20 names in a row reading on to one tall line, each by a number of its own
    /// to another, with ten tall labels level with every swatch. Each swatch is clear, as reading
    /// every label for it alone finds, and the labels kept stop at the page's. The names, each by
    /// its own number, are begun again once their text is long.
    #[test]
    fn names_read_on_by_many_ways_keep_no_more_labels_than_the_page_has() {
        let bars = QuantRect {
            x0: 0,
            y0: 5000,
            x1: 4000,
            y1: 8000,
        };
        let held = Held {
            own: &[],
            taken: &[],
        };
        let mut labels: Vec<Label> = (0..20)
            .map(|i| of_height(1000 + 10 * i, 2000, 100, "w"))
            .collect();
        labels.push(of_height(1000, 2110, 400, "w"));
        labels.extend((0..20).map(|i| of_height(1000 + 10 * i, 2510, 9, &(10 + i).to_string())));
        labels.push(of_height(1000, 2755, 400, "w"));
        labels.extend((0..10).map(|_| of_height(3000, 1950, 400, "w")));
        let s = QuantRect {
            x0: 800,
            y0: 2030,
            x1: 860,
            y1: 2070,
        };
        let mut reach = Reach::of(&labels, &[], &[], &[]);
        let mut below = Below::default();
        for k in 0..20 {
            let lines = pairwise::wrapped_name(&labels, k, &[]);
            assert_eq!(lines, [k, 20, 21 + k, 41]);
            assert!(!pairwise::between(s, bars, &labels, &[], &lines));
            let stands = between(s, bars, &labels, held, (k, &[]), &mut reach, &mut below);
            assert!(!stands, "{k}");
        }
        let kept: usize = below.clear.0.values().map(|(_, c)| c.level.len()).sum();
        assert_eq!((kept, below.kept, labels.len()), (50, 50, 52));
        reach.chains.most_text = 20;
        names_read_alike(&labels, &[], &mut reach);
    }

    /// **No more than [`AROUND`] labels are read around a line's next** (review): a line 400 tall
    /// over a row of numbers 2 tall, six quanta apart. Under a left edge between two of them none
    /// is next: over as many as are read, that is kept with every edge between the two; over one
    /// more, with that edge alone.
    #[test]
    fn a_row_of_many_labels_under_a_line_is_read_no_further_than_the_most() {
        for (row, all) in [(AROUND, true), (AROUND + 1, false)] {
            let mut labels = vec![of_height(1000, 0, 400, "w")];
            let row = i64::try_from(row).expect("small");
            labels.extend((0..row).map(|i| of_height(805 + 6 * i, 400, 2, "7")));
            let mut reach = Reach::of(&labels, &[], &[], &[]);
            for i in 0..row - 1 {
                let between = 807 + 6 * i;
                for x0 in between..between + 3 {
                    assert_eq!(pairwise::next(&labels[0], x0, &labels, &[]), None);
                    let (to, of) = reach.chains.step(0, x0, 0, &labels, &[]);
                    let edges = if all {
                        (between, between + 2)
                    } else {
                        (x0, x0)
                    };
                    assert_eq!((to, of.lo, of.hi), (None, edges.0, edges.1));
                }
            }
        }
    }

    /// **A swatch is lent only what a swatch below read of a line of its own name** (review): two
    /// names at one left edge whose lines read on to one, the second's first line above the
    /// first's, held, as is the line that joins them. The swatch beside the lower name is clear,
    /// but the upper name's lines are not its lines: the two lines the lower name reads before
    /// they join stand between the upper swatch and the bars. The failure this catches: a swatch
    /// lent what was read under another whose name ends where its own does but holds no line of
    /// it.
    #[test]
    fn a_swatch_is_lent_only_what_was_read_under_a_line_of_its_name() {
        let bars = QuantRect {
            x0: 0,
            y0: 5000,
            x1: 4000,
            y1: 8000,
        };
        // The lower name: five lines a line apart, from 2000.
        let mut labels: Vec<Label> = (0..5)
            .map(|i| line_at(1000, 2000 + 100 * i, 1400))
            .collect();
        // The upper name: a line from 1800, then one 300 tall whose foot meets the lower name's
        // fourth line, which both read on to.
        labels.push(line_at(1000, 1800, 1400));
        let mut tall = line_at(1000, 1990, 1400);
        tall.y1 = 2290;
        tall.h = 300;
        labels.push(tall);
        let ink: Vec<Bar> = Vec::new();
        let mut reach = Reach::of(&labels, &ink, &[], &[]);
        assert_eq!(wrapped_name(&labels, 0, &ink, &mut reach), [0, 1, 2, 3, 4]);
        assert_eq!(wrapped_name(&labels, 5, &ink, &mut reach), [5, 6, 3, 4]);
        let swatch = |y: i64| QuantRect {
            x0: 800,
            y0: y + 30,
            x1: 860,
            y1: y + 70,
        };
        let swatches = [(swatch(1800), 5), (swatch(2000), 0)];
        assert_eq!(
            ask_from_the_bars_up(&swatches, bars, &labels, &[0, 6], &ink),
            [true, false]
        );
    }

    /// **Swatches asked from the bars up read as each alone** (review): columns of lines at a few
    /// left edges, some a quantum apart or spread past half a line's height, of three heights, set
    /// over the last, flush under it or a gap past it, some with a bar just left, so names wrap,
    /// break, and two lines read on to one; labels anywhere, some numbers, some held; swatches beside lines and anywhere above the
    /// bars, and labels level with some, under their feet. Asked from the bars up with one
    /// [`Below`], each answers as reading every label for it alone did.
    #[test]
    fn swatches_asked_from_the_bars_up_read_as_each_alone() {
        let mut seed = 0x9e37_79b9_7f4a_7c15_u64;
        let mut next = |bound: i64| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            i64::try_from(seed % u64::try_from(bound).expect("positive")).expect("small")
        };
        let pick = |next: &mut dyn FnMut(i64) -> i64, n: usize| {
            usize::try_from(next(i64::try_from(n).expect("small"))).expect("small")
        };
        let (mut stood, mut clear) = (0, 0);
        for round in 0..1500 {
            // Some pages past `2^53`, where edges round as `f64`s.
            let at = if round % 4 == 3 { (1 << 53) - 5000 } else { 0 };
            let bars = QuantRect {
                x0: at,
                y0: at + 6000,
                x1: at + 3000,
                y1: at + 9000,
            };
            let mut labels: Vec<Label> = Vec::new();
            let mut ink: Vec<Bar> = Vec::new();
            let label = |x0: i64, y0: i64, h: i64, wide: i64, text: &str| Label {
                runs: Vec::new(),
                x0: at + x0,
                y0: at + y0,
                x1: at + x0 + wide,
                y1: at + y0 + h,
                h,
                base: at + y0 + 4 * h / 5,
                text: text.to_string(),
            };
            for _ in 0..1 + next(4) {
                let x0 = [500, 501, 1500, -300][pick(&mut next, 4)];
                let mut y0 = 1000 + 10 * next(200);
                let spread = [1, 1, 20, 35][pick(&mut next, 4)];
                for _ in 0..next(30) {
                    let h = [100, 100, 100, 60, 200][pick(&mut next, 5)];
                    let x = x0 + next(2 * spread + 1) - spread;
                    let text = ["w", "North", "12"][pick(&mut next, 3)];
                    labels.push(label(x, y0, h, 200 + 100 * next(10), text));
                    if next(8) == 0 {
                        ink.push(Bar {
                            rect: QuantRect {
                                x0: at + x - 150,
                                y0: at + y0 + h / 2 - 20,
                                x1: at + x - next(2),
                                y1: at + y0 + h / 2 + 20,
                            },
                            fill: Fill::BLACK,
                            rounded: false,
                        });
                    }
                    y0 += h + 20 * next(5) - 40;
                }
            }
            for _ in 0..next(6) {
                let h = [100, 60, 200, 400][pick(&mut next, 4)];
                let text = ["w", "North", "12"][pick(&mut next, 3)];
                let (x0, y0) = (next(5000) - 1000, 500 + next(6500));
                labels.push(label(x0, y0, h, 100 + 100 * next(10), text));
            }
            if labels.is_empty() {
                continue;
            }
            let swatches: Vec<(QuantRect, usize)> = (0..next(20))
                .map(|_| {
                    let k = pick(&mut next, labels.len());
                    let l = &labels[k];
                    let s = if next(4) == 0 {
                        let (x0, y0) = (at + next(4000) - 500, at + 500 + next(5000));
                        QuantRect {
                            x0,
                            y0,
                            x1: x0 + 60,
                            y1: y0 + 40 + next(40),
                        }
                    } else {
                        QuantRect {
                            x0: l.x0 - 200,
                            y0: l.cy() - 20 - next(30),
                            x1: l.x0 - 100,
                            y1: l.cy() + 20 + next(30),
                        }
                    };
                    (s, k)
                })
                .collect();
            for &(s, _) in &swatches {
                if next(3) == 0 {
                    let text = ["w", "North", "12"][pick(&mut next, 3)];
                    let x0 = [next(3000), 500, 1500][pick(&mut next, 3)];
                    let cy = s.y1 - at + next(100) - 20;
                    labels.push(label(x0, cy - 100, 200, 300, text));
                }
            }
            let held: Vec<usize> = (0..labels.len()).filter(|_| next(8) == 0).collect();
            let out = ask_from_the_bars_up(&swatches, bars, &labels, &held, &ink);
            stood += out.iter().filter(|&&b| b).count();
            clear += out.iter().filter(|&&b| !b).count();
        }
        assert!(stood > 8000 && clear > 1500, "{stood} {clear}");
    }

    /// **A label outside a name's tops has none of its own lines read** (review): a name of one
    /// line asked of a label far below it, which reads on to a line of its own, and that label's
    /// name asked of the line above it. The failure this catches: a label read to its own last
    /// line before it is found to be none of the name's.
    #[test]
    fn a_label_outside_a_names_tops_has_none_of_its_own_lines_read() {
        let line = |y0: i64| Label {
            runs: Vec::new(),
            x0: 0,
            y0,
            x1: 300,
            y1: y0 + 100,
            h: 100,
            base: y0,
            text: "w".to_string(),
        };
        let labels = vec![line(0), line(1000), line(1100)];
        let read = |reach: &Reach, k: usize| reach.chains.steps.0.keys().any(|&((u, _), _)| u == k);
        let mut reach = Reach::of(&labels, &[], &[], &[]);
        assert!(!reach.chains.holds(0, 1, &labels, &[]));
        assert!(!read(&reach, 1), "below");
        let mut reach = Reach::of(&labels, &[], &[], &[]);
        assert!(!reach.chains.holds(1, 0, &labels, &[]));
        assert!(!read(&reach, 0), "above");
        assert!(reach.chains.holds(1, 2, &labels, &[]));
    }

    /// **A name holds each of its lines, however many**, and no line above its first: 70 lines,
    /// and again with a line beside the first that reads on to the second too, so the jumps
    /// answer and the last is reached only by a jump of 64. The failures this catches: too few
    /// jumps, or a line taken for the first's beside it.
    #[test]
    fn a_name_holds_every_line_however_long() {
        let mut labels: Vec<Label> = (0_i64..70)
            .map(|i| Label {
                runs: Vec::new(),
                x0: 0,
                y0: 100 * i,
                x1: 500,
                y1: 100 * i + 100,
                h: 100,
                base: 100 * i,
                text: "w".to_string(),
            })
            .collect();
        for beside in [false, true] {
            if beside {
                labels.push(Label {
                    runs: Vec::new(),
                    x0: 0,
                    y0: 20,
                    x1: 500,
                    y1: 95,
                    h: 75,
                    base: 20,
                    text: "w".to_string(),
                });
            }
            let mut reach = Reach::of(&labels, &[], &[], &[]);
            if beside {
                assert!(reach.chains.holds(70, 69, &labels, &[]));
                assert!(reach.chains.holds(0, 69, &labels, &[]));
                assert!(!reach.chains.holds(0, 70, &labels, &[]));
                assert!(!reach.chains.holds(70, 0, &labels, &[]));
            }
            for o in 0..70 {
                assert!(reach.chains.holds(0, o, &labels, &[]), "{beside} {o}");
                assert_eq!(
                    reach.chains.holds(o, 0, &labels, &[]),
                    o == 0,
                    "{beside} {o}"
                );
            }
        }
    }

    /// **The index reads every chart as reading every label and every bar did**: labels of
    /// every height, some reading as numbers, set among bars and columns of either axis on a
    /// coarse grid, so edges meet, or a fine one, so they stand a point apart; some pages past
    /// where [`Reach`]'s boxes are built into trees, and some across `2^53`, where edges round as
    /// `f64`s.
    #[test]
    fn the_index_reads_every_chart_as_reading_every_label_did() {
        let mut seed = 0x2545_f491_4f6c_dd1d_u64;
        let mut next = |bound: u64| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            i64::try_from(seed % bound).expect("small")
        };
        let texts = ["12", "3.5", "40%", "-7", "2019", "North", "w", "1.2bn", ""];
        let heights = [-40, -10, -4, 0, 1, 3, 4, 7, 10, 13, 40, 100, 333];
        let (mut picked, mut past, mut placed, mut named) = (0, 0, 0, 0);
        let (mut wrapped, mut stood, mut clear, mut edged, mut reached) = (0, 0, 0, 0, 0);
        let (mut inked, mut not, mut ran, mut same) = (0, 0, 0, 0);
        // A box below a swatch, from a column's span and base.
        let c_box = |c: &Column| QuantRect {
            x0: c.lo,
            y0: c.base,
            x1: c.hi,
            y1: c.base + 300,
        };
        for round in 0..48 {
            let offset = if round % 4 == 3 { (1 << 53) - 1000 } else { 0 };
            let step: i64 = if round % 2 == 0 { 3 } else { 1 };
            let span = |n: u64| n * 3 / u64::try_from(step).expect("1 or 3");
            let many = if round % 3 == 2 { 700 } else { 40 };
            let at = |next: &mut dyn FnMut(u64) -> i64| offset + step * next(span(700)) - 300;
            let mut labels: Vec<Label> = (0..many)
                .map(|_| {
                    let (x0, y0) = (at(&mut next), at(&mut next));
                    let h = heights[usize::try_from(next(13)).expect("small")];
                    Label {
                        runs: Vec::new(),
                        x0,
                        y0,
                        x1: x0 + step * next(span(60)),
                        y1: y0 + step * next(span(40)),
                        h,
                        base: y0,
                        text: texts[usize::try_from(next(9)).expect("small")].to_string(),
                    }
                })
                .collect();
            // Stacks of lines, each set just below the last, so names wrap.
            for _ in 0..6 {
                let (x0, mut y0) = (at(&mut next), at(&mut next));
                for _ in 0..3 {
                    let h = 3 * next(14);
                    labels.push(Label {
                        runs: Vec::new(),
                        x0: x0 + next(3) - 1,
                        y0,
                        x1: x0 + 60,
                        y1: y0 + h,
                        h,
                        base: y0,
                        text: texts[usize::try_from(next(9)).expect("small")].to_string(),
                    });
                    y0 += h + 3 * next(3) - 3;
                }
            }
            let many = u64::try_from(labels.len()).expect("small");
            let mut ink: Vec<Bar> = (0..many)
                .map(|_| {
                    let (x0, y0) = (at(&mut next), at(&mut next));
                    Bar {
                        rect: QuantRect {
                            x0,
                            y0,
                            x1: x0 + step * next(span(200)) - 30,
                            y1: y0 + step * next(span(200)) - 30,
                        },
                        fill: Fill::BLACK,
                        rounded: false,
                    }
                })
                .collect();
            // Bars that end at a third of the labels' left edges, just short of it or just past.
            for l in labels.iter().step_by(3) {
                let x1 = l.x0 + next(5) - 1;
                let rect = QuantRect {
                    x0: x1 - 300,
                    y0: l.y0.min(l.y1) - 3,
                    x1,
                    y1: l.y0.max(l.y1) + 3,
                };
                ink.push(Bar {
                    rect,
                    fill: Fill::BLACK,
                    rounded: false,
                });
            }
            let dots: Vec<Bar> = ink.iter().step_by(3).copied().collect();
            let mut reach = Reach::of(&labels, &ink, &dots, &[]);
            for _ in 0..40 {
                let axis = [Axis::Vertical, Axis::Horizontal][usize::try_from(next(2)).expect("2")];
                let (lo, base) = (at(&mut next), at(&mut next));
                let c = Column {
                    segs: vec![0; usize::try_from(1 + next(2)).expect("2")],
                    lo,
                    hi: lo + step * next(span(100)) - 30,
                    base,
                    end: base + step * next(span(300)) - 450,
                };
                let (x0, y0) = (at(&mut next), at(&mut next));
                let r = QuantRect {
                    x0,
                    y0,
                    x1: x0 + step * next(span(100)) - 30,
                    y1: y0 + step * next(span(100)) - 30,
                };
                let read = picks(axis, r, &c, &labels, &mut reach);
                assert_eq!(read, pairwise::picks(axis, r, &c, &labels), "{r:?} {c:?}");
                picked += read.iter().filter(|p| p.1).count();
                past += read.iter().filter(|p| !p.1).count();
                // A single bar that ends at a number's reach, just short of it or just past.
                let from = usize::try_from(next(many)).expect("small");
                if let Some(k) = (from..labels.len())
                    .chain(0..from)
                    .map(|o| &labels[o])
                    .find(|k| number(&k.text).is_some())
                {
                    let axis =
                        [Axis::Vertical, Axis::Horizontal][usize::try_from(next(2)).expect("2")];
                    let (mid, end) = match axis {
                        Axis::Vertical => (k.cx(), k.y1 + (3 * k.h).div_euclid(2)),
                        Axis::Horizontal => (k.cy(), k.x0 - 3 * k.h),
                    };
                    let c = Column {
                        segs: vec![0],
                        lo: mid - 10,
                        hi: mid + 10,
                        base,
                        end: end - 1 + next(3),
                    };
                    let far = QuantRect {
                        x0: offset + 100_000,
                        y0: offset + 100_000,
                        x1: offset + 100_000,
                        y1: offset + 100_000,
                    };
                    let read = picks(axis, far, &c, &labels, &mut reach);
                    assert_eq!(read, pairwise::picks(axis, far, &c, &labels), "{c:?}");
                    reached += read.len();
                }
                let gap = step * next(span(300)) - 60;
                let below = at_base(axis, (c.lo, c.hi, c.base), gap, &labels, &mut reach);
                assert_eq!(
                    below,
                    pairwise::at_base(axis, (c.lo, c.hi, c.base), gap, &labels)
                );
                placed += below.len();
                let names = beside_swatch(r, &labels, &mut reach);
                assert_eq!(names, pairwise::beside_swatch(r, &labels), "{r:?}");
                named += names.len();
                let first = usize::try_from(next(many)).expect("small");
                let lines = wrapped_name(&labels, first, &ink, &mut reach);
                assert_eq!(
                    lines,
                    pairwise::wrapped_name(&labels, first, &ink),
                    "{first}"
                );
                wrapped += usize::from(lines.len() > 1);
                // The name holds its lines and no other label, and reads as another does where
                // their lines' text joins alike.
                for o in 0..labels.len() {
                    let holds = reach.chains.holds(first, o, &labels, &ink);
                    assert_eq!(holds, lines.contains(&o), "{first} {o}");
                }
                let other = usize::try_from(next(many)).expect("small");
                let alike = reach.chains.name(first, &labels, &ink)
                    == reach.chains.name(other, &labels, &ink);
                let theirs = pairwise::wrapped_name(&labels, other, &ink);
                assert_eq!(
                    alike,
                    joined(&labels, &lines) == joined(&labels, &theirs),
                    "{first} {other}"
                );
                same += usize::from(alike && lines != theirs);
                let mut held: Vec<usize> = (0..labels.len()).filter(|_| next(4) == 0).collect();
                held.sort_unstable();
                let kept = Held {
                    own: &held,
                    taken: &[],
                };
                let stands = between(
                    r,
                    c_box(&c),
                    &labels,
                    kept,
                    (first, &ink),
                    &mut reach,
                    &mut Below::default(),
                );
                assert_eq!(
                    stands,
                    pairwise::between(r, c_box(&c), &labels, &held, &lines)
                );
                stood += usize::from(stands);
                clear += usize::from(!stands);
                // A swatch and bars that hold one label at an edge, just inside or just past it:
                // a label no cell holds, no line of the name, and no number.
                let from = usize::try_from(next(many)).expect("small");
                let x = (from..labels.len())
                    .chain(0..from)
                    .find(|o| {
                        held.binary_search(o).is_err()
                            && !lines.contains(o)
                            && number(&labels[*o].text).is_none()
                    })
                    .map_or(&labels[first], |o| &labels[o]);
                let (cy, gap) = (x.cy(), 4 * x.h.abs() + 10);
                let s = QuantRect {
                    x0: x.x0,
                    y0: cy - 1 - gap,
                    x1: x.x0,
                    y1: cy - 1 - next(2),
                };
                let mut bars = QuantRect {
                    x0: x.x0 - 5,
                    y0: cy + 1,
                    x1: x.x1 + 5,
                    y1: cy + 300,
                };
                match next(3) {
                    0 => bars.x0 = x.x1 - 1 + next(2),
                    1 => bars.x1 = x.x0 + 1 - next(2),
                    _ => {}
                }
                let kept = Held {
                    own: &held,
                    taken: &[],
                };
                let stands = between(
                    s,
                    bars,
                    &labels,
                    kept,
                    (first, &ink),
                    &mut reach,
                    &mut Below::default(),
                );
                assert_eq!(stands, pairwise::between(s, bars, &labels, &held, &lines));
                edged += usize::from(stands);
                // A box round every bar, or one some bars are drawn round.
                let bars = if next(3) == 0 {
                    QuantRect {
                        x0: offset - 400,
                        y0: offset - 400,
                        x1: offset + 2000,
                        y1: offset + 2000,
                    }
                } else {
                    r
                };
                for _ in 0..8 {
                    let l = &labels[usize::try_from(next(many)).expect("small")];
                    let on = on_ink(l, &ink, bars, &mut reach);
                    assert_eq!(on, pairwise::on_ink(l, &ink, bars), "{l:?} {bars:?}");
                    inked += usize::from(on);
                    not += usize::from(!on);
                    // A swatch of the page's, or one drawn nowhere.
                    let s = match next(3) {
                        0 => dots[usize::try_from(next(many)).expect("small") % dots.len()],
                        1 => ink[usize::try_from(next(many)).expect("small")],
                        _ => Bar {
                            rect: r,
                            fill: Fill::BLACK,
                            rounded: false,
                        },
                    };
                    let runs = runs_into(l, &s, &ink, &dots, &mut reach);
                    assert_eq!(runs, pairwise::runs_into(l, &s, &ink, &dots), "{l:?} {s:?}");
                    ran += usize::from(runs);
                }
            }
        }
        assert!(
            picked > 500
                && past > 100
                && reached > 300
                && placed > 1000
                && named > 300
                && wrapped > 50
                && stood > 300
                && clear > 300
                && edged > 300
                && inked > 500
                && not > 500
                && ran > 300
                && same > 0,
            "{picked} {past} {reached} {placed} {named} {wrapped} {stood} {clear} {edged} {inked} {not} {ran} {same}"
        );
    }

    /// The chart rule's code before its bars were looked up, kept to check the lookups against.
    mod pairwise_bars {
        #![allow(clippy::too_many_arguments)]
        use super::super::*;

        pub(super) fn ink(bars: &[Bar], page_area: i128) -> Vec<Bar> {
            let mut cand: Vec<Bar> = bars
                .iter()
                .copied()
                .filter(|b| {
                    let r = b.rect;
                    b.fill.count != 0
                        && !b.fill.is_white()
                        && r.x1 - r.x0 >= MIN_BAR
                        && r.y1 - r.y0 >= MIN_BAR
                        && 4 * i128::from(r.x1 - r.x0) * i128::from(r.y1 - r.y0) < page_area
                })
                .collect();
            cand.sort_by_key(|b| (b.fill, b.rect.x0, b.rect.y0, b.rect.x1, b.rect.y1));
            let mut out: Vec<Bar> = Vec::new();
            for b in cand {
                let twice = out
                    .iter()
                    .rev()
                    .take_while(|k| k.fill == b.fill && b.rect.x0 - k.rect.x0 <= SAME_EDGE)
                    .any(|k| {
                        (k.rect.y0 - b.rect.y0).abs() <= SAME_EDGE
                            && (k.rect.x1 - b.rect.x1).abs() <= SAME_EDGE
                            && (k.rect.y1 - b.rect.y1).abs() <= SAME_EDGE
                    });
                if !twice {
                    out.push(b);
                }
            }
            out
        }

        pub(super) fn columns(ink: &[Bar], axis: Axis) -> Vec<Column> {
            let mut order: Vec<usize> = (0..ink.len()).collect();
            order.sort_by_key(|&i| (span(&ink[i], axis), i));
            let mut groups: Vec<Vec<usize>> = Vec::new();
            for i in order {
                let (lo, hi) = span(&ink[i], axis).0;
                let home = groups
                    .iter_mut()
                    .rev()
                    .take_while(|g| span(&ink[g[0]], axis).0 .0 >= lo - SAME_EDGE)
                    .find(|g| {
                        let (glo, ghi) = span(&ink[g[0]], axis).0;
                        (glo - lo).abs() <= SAME_EDGE && (ghi - hi).abs() <= SAME_EDGE
                    });
                match home {
                    Some(g) => g.push(i),
                    None => groups.push(vec![i]),
                }
            }
            let mut out = Vec::new();
            for mut g in groups {
                g.sort_by_key(|&i| (span(&ink[i], axis).1, i));
                let mut chains: Vec<Vec<usize>> = Vec::new();
                for i in g {
                    match chains.last_mut() {
                        // A stack's segments are its series: two touching segments of one colour are a
                        // row of shaded cells or a bar drawn in pieces, never one stack.
                        Some(c)
                            if (span(&ink[i], axis).1 .0
                                - span(&ink[*c.last().expect("a chain holds a bar")], axis)
                                    .1
                                     .1)
                                .abs()
                                <= SAME_EDGE
                                && !ink[i]
                                    .fill
                                    .same(ink[*c.last().expect("a chain holds a bar")].fill) =>
                        {
                            c.push(i)
                        }
                        _ => chains.push(vec![i]),
                    }
                }
                for c in chains {
                    let (lo, hi) = span(&ink[c[0]], axis).0;
                    let first = span(&ink[c[0]], axis).1;
                    let last = span(&ink[*c.last().expect("a chain holds a bar")], axis).1;
                    out.push(match axis {
                        Axis::Vertical => Column {
                            base: last.1,
                            end: first.0,
                            segs: c.into_iter().rev().collect(),
                            lo,
                            hi,
                        },
                        Axis::Horizontal => Column {
                            base: first.0,
                            end: last.1,
                            segs: c,
                            lo,
                            hi,
                        },
                    });
                }
            }
            out
        }

        pub(super) fn gap_groups(run: Vec<Column>, colours: &[Fill], axis: Axis) -> Option<Chart> {
            let gaps: Vec<i64> = run.windows(2).map(|w| w[1].lo - w[0].hi).collect();
            let narrowest = *gaps.iter().min()?;
            let inside = narrowest.max(0) * 3 / 2 + SAME_EDGE;
            let widest_inside = gaps
                .iter()
                .copied()
                .filter(|&g| g <= inside)
                .max()
                .unwrap_or(narrowest);
            let between = gaps.iter().copied().filter(|&g| g > inside).min()?;
            if between <= 2 * widest_inside.max(SAME_EDGE) {
                return None;
            }
            let mut groups: Vec<Vec<usize>> = vec![vec![0]];
            for (i, &g) in gaps.iter().enumerate() {
                if g > inside {
                    groups.push(Vec::new());
                }
                groups.last_mut().expect("a group").push(i + 1);
            }
            if groups.len() < MIN_BARS || groups.iter().all(|g| g.len() < 2) {
                return None;
            }
            // Each colour: the groups holding it, and the sum of its first places there.
            let mut seen: Vec<(Fill, usize, usize)> = Vec::new();
            for g in &groups {
                for (place, &k) in g.iter().enumerate() {
                    if g[..place].iter().any(|&j| colours[j].same(colours[k])) {
                        continue; // a group counts once
                    }
                    match seen.iter_mut().find(|c| c.0.same(colours[k])) {
                        Some(c) => {
                            c.1 += 1;
                            c.2 += place;
                        }
                        None => seen.push((colours[k], 1, place)),
                    }
                }
            }
            let mut series: Vec<(Fill, usize, usize)> =
                seen.into_iter().filter(|c| c.1 >= 2).collect();
            // Decision #107: one colour every group holds, and beside it in each group of two a bar of a
            // colour no other group holds — a series coloured by category, the colour at its place in the
            // first group standing for it; the others take the series of their places.
            if let [shared] = series[..] {
                if shared.1 == groups.len() && groups.iter().all(|g| g.len() == 2) {
                    if let Some(place) = groups[0].iter().position(|&k| !colours[k].same(shared.0))
                    {
                        series.push((colours[groups[0][place]], 1, place));
                    }
                }
            }
            if series.len() < 2 {
                return None;
            }
            // By mean place, compared without dividing: a/b against c/d as a·d against c·b.
            series.sort_by(|a, b| (a.2 * b.1).cmp(&(b.2 * a.1)));
            let fills: Vec<Fill> = series.iter().map(|s| s.0).collect();
            let mut of: Vec<Vec<usize>> = Vec::with_capacity(groups.len());
            for g in &groups {
                let mut slot = Vec::with_capacity(g.len());
                for (place, &k) in g.iter().enumerate() {
                    match fills.iter().position(|f| f.same(colours[k])) {
                        Some(s) => slot.push(s),
                        None if g.len() == fills.len() => slot.push(place),
                        None => return None,
                    }
                }
                if slot.iter().enumerate().any(|(i, s)| slot[..i].contains(s)) {
                    return None;
                }
                of.push(slot);
            }
            let mut run: Vec<Option<Column>> = run.into_iter().map(Some).collect();
            Some(Chart {
                axis,
                groups: groups
                    .iter()
                    .map(|g| {
                        g.iter()
                            .map(|&k| run[k].take().expect("each column once"))
                            .collect()
                    })
                    .collect(),
                stacked: false,
                slots: Some(Slots { fills, of }),
                by_category: false,
            })
        }

        pub(super) fn in_order(points: &[(i64, Value)]) -> bool {
            let zero = Value {
                mantissa: 0,
                scale: 0,
                unit: 0,
            };
            let pts: Vec<&(i64, Value)> =
                points.iter().filter(|(l, v)| *l > 0 && *v > zero).collect();
            if pts.len() < 2 {
                return false;
            }
            pts.iter().all(|&&(l1, v1)| {
                pts.iter()
                    .all(|&&(l2, v2)| !(10 * l1 < 9 * l2 && v1 > v2 || 4 * l1 < 3 * l2 && v1 >= v2))
            })
        }

        pub(super) fn at_height<'a>(
            categories: &'a [Vec<usize>],
            labels: &[Label],
            (lo, hi): (i64, i64),
        ) -> Option<&'a Vec<usize>> {
            let mut at = categories.iter().filter(|c| {
                let y0 = c.iter().map(|&k| labels[k].y0).min().unwrap_or(0);
                let y1 = c.iter().map(|&k| labels[k].y1).max().unwrap_or(0);
                (lo..=hi).contains(&(y0 + y1).div_euclid(2))
            });
            let first = at.next()?;
            at.next().is_none().then_some(first)
        }

        pub(super) fn legend(
            fill: Fill,
            chart: &Chart,
            labels: &[Label],
            ink: &[Bar],
            dots: &[Bar],
            (bars, near): (QuantRect, QuantRect),
            boxes: &[(QuantRect, Fill)],
            used: &[usize],
            reach: &mut Reach,
        ) -> Option<usize> {
            // Sorted (review), so a bar is looked up, where reading the chart's bars for each bar on the
            // page was quadratic in a page's bars.
            let mut mine: Vec<usize> = chart
                .groups
                .iter()
                .flatten()
                .flat_map(|c| c.segs.clone())
                .collect();
            mine.sort_unstable();
            let ours = |i: &usize| mine.binary_search(i).is_ok();
            let mut held = used.to_vec();
            held.sort_unstable();
            let small = |b: &Bar| b.rect.x1 - b.rect.x0 <= 2500 && b.rect.y1 - b.rect.y0 <= 2500;
            let dist = |r: QuantRect, x: i64, y: i64| -> i64 {
                let dx = (r.x0 - x).max(0).max(x - r.x1);
                let dy = (r.y0 - y).max(0).max(y - r.y1);
                hypot_floor(dx, dy)
            };
            let swatches: Vec<Bar> = ink
                .iter()
                .enumerate()
                .filter(|&(si, s)| small(s) && !s.rounded && !ours(&si))
                .map(|(_, s)| *s)
                .chain(dots.iter().copied())
                .collect();
            let mut found: Vec<(i64, usize)> = Vec::new();
            for s in &swatches {
                if !s.fill.near(fill) {
                    continue;
                }
                let (sx, sy) = (
                    (s.rect.x0 + s.rect.x1).div_euclid(2),
                    (s.rect.y0 + s.rect.y1).div_euclid(2),
                );
                let names = beside_swatch(s.rect, labels, reach);
                let [k] = names[..] else { continue };
                let l = &labels[k];
                if number(&l.text).is_some() && !is_year(&l.text) {
                    continue;
                }
                // The name runs into the next entry: its square, or its dot.
                if runs_into(l, s, ink, dots, reach) {
                    continue;
                }
                let d = dist(near, sx, sy);
                if d > (bars.x1 - bars.x0).max(bars.y1 - bars.y0) {
                    continue; // too far to be this chart's
                }
                if boxes
                    .iter()
                    .any(|&(b, f)| f.same(fill) && b != bars && dist(b, sx, sy) < d)
                {
                    continue; // nearer another chart of the colour
                }
                let swatch = i128::from(s.rect.x1 - s.rect.x0) * i128::from(s.rect.y1 - s.rect.y0);
                if ink.iter().enumerate().any(|(oi, o)| {
                    o.fill.same(fill)
                        && !ours(&oi)
                        && i128::from(o.rect.x1 - o.rect.x0) * i128::from(o.rect.y1 - o.rect.y0)
                            > 4 * swatch
                        && dist(o.rect, sx, sy) < d
                }) {
                    continue; // bars of its colour stand nearer: another chart's legend
                }
                let lines = super::pairwise::wrapped_name(labels, k, ink);
                if sy < bars.y0 && super::pairwise::between(s.rect, bars, labels, &held, &lines) {
                    continue; // text stands between the legend and this chart
                }
                found.push((d, k));
            }
            found.sort_unstable();
            let &(d, k) = found.first()?;
            let name = joined(labels, &super::pairwise::wrapped_name(labels, k, ink));
            if found.iter().any(|&(od, ok)| {
                joined(labels, &super::pairwise::wrapped_name(labels, ok, ink)) != name
                    && od < 2 * d + 500
            }) {
                return None;
            }
            Some(k)
        }

        pub(super) fn beside(
            fill: Fill,
            chart: &Chart,
            labels: &[Label],
            ink: &[Bar],
            used: &[usize],
        ) -> Vec<usize> {
            let columns: Vec<&Column> = chart.groups.iter().flatten().collect();
            for (column, left) in [(columns.first(), true), (columns.last(), false)] {
                let Some(column) = column else { continue };
                let Some(r) = column
                    .segs
                    .iter()
                    .map(|&s| ink[s])
                    .find(|b| b.fill.same(fill))
                    .map(|b| b.rect)
                else {
                    continue;
                };
                let width = column.thickness();
                let mut lines: Vec<usize> = (0..labels.len())
                    .filter(|&k| {
                        let l = &labels[k];
                        !used.contains(&k)
                            && (r.y0..=r.y1).contains(&l.cy())
                            && (number(&l.text).is_none() || is_year(&l.text))
                            && l.text.chars().count() < crate::tracks::PROSE_LINE_CHARS
                            && if left {
                                l.x1 <= r.x0 && r.x0 - l.x1 <= width
                            } else {
                                l.x0 >= r.x1 && l.x0 - r.x1 <= width
                            }
                    })
                    .collect();
                lines.sort_by_key(|&k| (labels[k].y0, k));
                if !lines.is_empty()
                    && lines
                        .windows(2)
                        .all(|w| 5 * (labels[w[1]].y0 - labels[w[0]].y1) <= 4 * labels[w[1]].h)
                {
                    return lines;
                }
            }
            Vec::new()
        }

        pub(super) fn title(labels: &[Label], chart: QuantRect, used: &[usize]) -> Option<usize> {
            let above: Vec<usize> = (0..labels.len())
                .filter(|&k| {
                    let l = &labels[k];
                    !used.contains(&k)
                        && l.y1 <= chart.y0
                        && chart.y0 - l.y1 <= 4 * l.h
                        && l.x0 < chart.x1
                        && chart.x0 < l.x1
                })
                .collect();
            let &first = above
                .iter()
                .max_by_key(|&&k| (labels[k].y1, std::cmp::Reverse(k)))?;
            let alone = labels
                .iter()
                .filter(|o| {
                    10 * (o.base - labels[first].base).abs() <= 3 * labels[first].h
                        && o.x1 > chart.x0
                        && o.x0 < chart.x1
                })
                .count()
                == 1;
            let text = &labels[first].text;
            if !alone || text.ends_with('.') || !only_years(text) {
                return None;
            }
            // Only a one-line title names a column: a cell holds one label.
            if above.iter().any(|&k| {
                k != first
                    && 0 <= labels[first].y0 - labels[k].y1
                    && 5 * (labels[first].y0 - labels[k].y1) <= 3 * labels[k].h
            }) {
                return None;
            }
            Some(first)
        }

        pub(super) fn panel_title(
            labels: &[Label],
            rects: &[QuantRect],
            i: usize,
            held: &[usize],
        ) -> Vec<usize> {
            let b = rects[i];
            let over = |l: &Label, r: &QuantRect| l.x0 < r.x1 && r.x0 < l.x1;
            let ok = |k: usize| {
                let l = &labels[k];
                !held.contains(&k)
                    && over(l, &b)
                    && rects.iter().enumerate().all(|(j, r)| j == i || !over(l, r))
                    && (number(&l.text).is_none() || is_year(&l.text))
            };
            let Some(first) = (0..labels.len())
                .filter(|&k| {
                    ok(k) && labels[k].y1 <= b.y0 && b.y0 - labels[k].y1 <= 4 * labels[k].h
                })
                .max_by_key(|&k| (labels[k].y1, k))
            else {
                return Vec::new();
            };
            let mut block = vec![first];
            loop {
                let top = &labels[*block.last().expect("a line")];
                let next = (0..labels.len())
                    .filter(|&k| {
                        ok(k)
                            && !block.contains(&k)
                            && labels[k].cy() < top.cy()
                            && 5 * (top.y0 - labels[k].y1) <= 3 * labels[k].h
                    })
                    .max_by_key(|&k| (labels[k].y1, k));
                match next {
                    Some(k) => block.push(k),
                    None => break,
                }
            }
            block.reverse();
            block
        }

        pub(super) fn distinct(colours: &[Fill]) -> bool {
            colours
                .iter()
                .enumerate()
                .all(|(i, f)| colours[..i].iter().all(|g| !g.same(*f)))
        }

        pub(super) fn next_right(
            boxes: &[QuantRect],
            kept: impl Fn(usize) -> bool,
            last: QuantRect,
        ) -> Option<usize> {
            (0..boxes.len())
                .filter(|&p| {
                    let b = boxes[p];
                    kept(p) && b.x0 > last.x1 && b.y0 < last.y1 && last.y0 < b.y1
                })
                .min_by_key(|&p| (boxes[p].x0, p))
        }
    }

    /// A xorshift sequence: the same pages every run.
    struct Rng(u64);

    impl Rng {
        fn next(&mut self, bound: u64) -> i64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            i64::try_from(self.0 % bound).expect("small")
        }

        fn index(&mut self, n: usize) -> usize {
            let k = self.next(u64::try_from(n).expect("small"));
            usize::try_from(k).expect("small")
        }

        fn pick<'a, T>(&mut self, xs: &'a [T]) -> &'a T {
            &xs[self.index(xs.len())]
        }

        /// Up to `n` quanta, `n` itself included.
        fn upto(&mut self, n: i64) -> i64 {
            self.next(u64::try_from(n.max(0) + 1).expect("small"))
        }
    }

    /// **Each space drawn as a run of its own goes to the label reading every label gave it to**
    /// (review): lines of runs 10 to 320 tall close enough for a space to be on two or more, and
    /// spaces on a line's reach and a label's edges, and a quantum either side. And as
    /// [`spaces_within`] counts on: one line above a space at most reaches it, and each below it
    /// that does stands over twice as far down as the one before.
    #[test]
    fn each_space_goes_to_the_label_reading_every_label_gave_it_to() {
        let mut r = Rng(0x2545_f491_4f6c_dd1d);
        let (mut held, mut on_two, mut later, mut at_reach, mut most) = (0, 0, 0, 0, 0);
        for page in 0..3000 {
            let mut runs: Vec<TrackRun<'static>> = (0..4 + r.index(16))
                .map(|_| {
                    let (x, y) = (r.next(600), r.next(500));
                    let h = *r.pick(&[10, 10, 20, 40, 80, 160, 320]);
                    TrackRun {
                        x,
                        y,
                        em: None,
                        rect: Some(QuantRect {
                            x0: x,
                            y0: y - 4 * h / 5,
                            x1: x + 1 + r.next(120),
                            y1: y + h / 5,
                        }),
                        text: ["a", "b ", " c", "12"][r.index(4)],
                        claimed: r.next(12) == 0,
                    }
                })
                .collect();
            let ink = labels(&runs);
            for _ in 0..24 {
                let (x, y) = if ink.is_empty() {
                    (r.next(600), r.next(500))
                } else {
                    let l = r.pick(&ink);
                    let reach = 3 * l.h / 10;
                    let x = *r.pick(&[l.x0, l.x0 + 1, l.cx(), l.x1 - 1, l.x1]);
                    let dy = *r.pick(&[-reach - 1, -reach, 0, reach, reach + 1]);
                    (x, l.base + dy)
                };
                let at = r.index(runs.len() + 1);
                let space = TrackRun {
                    x,
                    y,
                    em: None,
                    rect: None,
                    text: [" ", " ", "\u{a0}", "\t ", ""][r.index(5)],
                    claimed: r.next(12) == 0,
                };
                runs.insert(at, space);
            }
            let read = labels(&runs);
            let want = pairwise::spaces_within(&runs, &read);
            assert_eq!(spaces_within(&runs, &read), want, "page {page}");
            for (k, l) in read.iter().enumerate() {
                let (ink, spaces): (Vec<usize>, Vec<usize>) = l
                    .runs
                    .iter()
                    .partition(|&&i| !runs[i].text.trim().is_empty());
                let wanted: Vec<usize> = want
                    .iter()
                    .filter(|&(_, &of)| of == k)
                    .map(|(&i, _)| i)
                    .collect();
                assert_eq!(spaces, wanted, "page {page}");
                assert_eq!(l.runs, [ink, spaces].concat(), "page {page}");
            }
            held += want.len();
            for (i, s) in runs.iter().enumerate().filter(|(_, s)| s.rect.is_none()) {
                let on = |l: &&Label| 10 * (s.y - l.base).abs() <= 3 * l.h;
                let mut reached: Vec<i64> = read.iter().filter(on).map(|l| l.base - s.y).collect();
                reached.dedup();
                let above = reached.iter().filter(|&&d| d <= 0).count();
                assert!(above <= 1, "page {page}: {reached:?}");
                let below = &reached[above..];
                assert!(below.windows(2).all(|w| w[1] > 2 * w[0]), "{reached:?}");
                most = most.max(reached.len());
                if let Some(&k) = want.get(&i) {
                    let within = |l: &&Label| on(l) && l.x0 < s.x && s.x < l.x1;
                    on_two += usize::from(read.iter().filter(within).count() > 1);
                    later += usize::from(reached.first().is_some_and(|&d| d != read[k].base - s.y));
                    at_reach += usize::from(10 * (s.y - read[k].base).abs() == 3 * read[k].h);
                }
            }
        }
        // The pages hold what they are for.
        let seen = [held, on_two, later, at_reach];
        assert!(
            seen.iter().all(|&n| n > 500) && most >= 3,
            "{seen:?} {most}"
        );
    }

    /// **The chart rule groups every page's bars as comparing every pair of them did**: bars whose
    /// edges stand on a grid of half [`SAME_EDGE`], give or take a quantum, so they meet, stand
    /// `SAME_EDGE` apart or a quantum more; in colours that are one, near, unknown or white; some
    /// pages across `2^53`. And the numbers' order, and a panel's category at a group's height, as
    /// comparing every pair did.
    #[test]
    fn the_chart_rule_groups_every_bar_as_comparing_every_pair_did() {
        let mut r = Rng(0x9e37_79b9_7f4a_7c15);
        let palette = [
            rgb(0, 300, 800),
            rgb(0, 300, 805),
            rgb(900, 100, 0),
            Fill {
                components: [500, 0, 0, 0],
                count: 1,
            },
            Fill {
                components: [0; 4],
                count: 0,
            },
            rgb(1000, 1000, 1000),
        ];
        let numbers = [
            "1",
            "2",
            "10",
            "1.5",
            "1.50",
            "2k",
            "0.002m",
            "3bn",
            "-4",
            "0",
            "12%",
            "9.999999",
            "999999999999999999",
            "1,000",
            "0.5b",
        ];
        let (mut twice, mut stacks, mut grouped, mut ordered, mut found) = (0, 0, 0, 0, 0);
        for round in 0..60 {
            let offset = if round % 4 == 3 {
                (1 << 53) - 100_000
            } else {
                0
            };
            let many = if round % 3 == 2 { 600 } else { 50 };
            let edge = |r: &mut Rng, n: u64| offset + 25 * r.next(n) + r.next(3) - 1;
            let bars: Vec<Bar> = (0..many)
                .map(|_| {
                    let (x0, y0) = (edge(&mut r, 16), edge(&mut r, 16));
                    let (w, h) = (75 + 25 * r.next(12), 75 + 25 * r.next(12));
                    Bar {
                        rect: QuantRect {
                            x0,
                            y0,
                            x1: x0 + w + r.next(3) - 1,
                            y1: y0 + h + r.next(3) - 1,
                        },
                        fill: *r.pick(&palette),
                        rounded: false,
                    }
                })
                .collect();
            let kept = ink(&bars, PAGE);
            assert_eq!(kept, pairwise_bars::ink(&bars, PAGE), "round {round}");
            let candidates = bars
                .iter()
                .filter(|b| {
                    let q = b.rect;
                    b.fill.count != 0
                        && !b.fill.is_white()
                        && q.x1 - q.x0 >= MIN_BAR
                        && q.y1 - q.y0 >= MIN_BAR
                })
                .count();
            twice += candidates - kept.len();
            for axis in [Axis::Vertical, Axis::Horizontal] {
                let new = columns(&kept, axis);
                let old = pairwise_bars::columns(&kept, axis);
                assert_eq!(format!("{new:?}"), format!("{old:?}"), "round {round}");
                stacks += new.iter().filter(|c| c.segs.len() > 1).count();
            }
            // Runs of columns, grouped by their gaps: each place a colour, but for one in four at
            // random, or each group a colour every group holds beside one of its own (decision
            // #107).
            for _ in 0..20 {
                let shared = r.next(3) == 0;
                let size = 2 + r.next(3);
                let wide = 100 + 100 * r.next(5);
                let (mut run, mut colours) = (Vec::new(), Vec::new());
                let mut x = offset;
                for i in 0..4 + r.index(9) {
                    let place = i64::try_from(i).expect("small") % size;
                    run.push(Column {
                        segs: vec![i],
                        lo: x,
                        hi: x + wide,
                        base: 0,
                        end: 0,
                    });
                    colours.push(match (shared, i % 2) {
                        (true, 0) => palette[0],
                        (true, _) => rgb(7 * i32::try_from(i).expect("small"), 0, 0),
                        (false, _) if r.next(4) == 0 => *r.pick(&palette[..5]),
                        (false, _) => palette[usize::try_from(place).expect("small")],
                    });
                    let far = r.next(8) == 0
                        || (if shared {
                            i % 2 == 1
                        } else {
                            place == size - 1
                        });
                    x += wide
                        + if far {
                            1000 + 25 * r.next(8)
                        } else {
                            25 * r.next(6)
                        };
                }
                let axis = if r.next(2) == 0 {
                    Axis::Vertical
                } else {
                    Axis::Horizontal
                };
                assert_eq!(distinct(&colours), pairwise_bars::distinct(&colours));
                // And with the colours unknown, all or some.
                let unknown = Fill {
                    components: [0; 4],
                    count: 0,
                };
                let mut blind = colours.clone();
                for (i, f) in blind.iter_mut().enumerate() {
                    if i % 2 == 0 || round % 3 == 0 {
                        *f = unknown;
                    }
                }
                assert_eq!(distinct(&blind), pairwise_bars::distinct(&blind));
                let new = gap_groups(run.clone(), &colours, axis);
                let old = pairwise_bars::gap_groups(run, &colours, axis);
                assert_eq!(format!("{new:?}"), format!("{old:?}"), "round {round}");
                grouped += usize::from(new.is_some());
            }
            // Lengths on a grid of a hundred, give or take one, so one stands a tenth or a third
            // longer than another or a quantum off; numbers in their lengths' order, but for two
            // swapped half the time.
            for _ in 0..40 {
                let mut lengths: Vec<i64> = (0..r.next(12))
                    .map(|_| 100 * r.next(30) - 200 + r.next(3) - 1)
                    .collect();
                let mut values: Vec<Value> = lengths
                    .iter()
                    .map(|_| {
                        let text: &&str = r.pick(&numbers);
                        number(text).expect("a number")
                    })
                    .collect();
                lengths.sort_unstable();
                values.sort();
                if values.len() >= 2 && r.next(2) == 0 {
                    let (a, b) = (r.index(values.len()), r.index(values.len()));
                    values.swap(a, b);
                }
                let points: Vec<(i64, Value)> = lengths.into_iter().zip(values).collect();
                assert_eq!(in_order(&points), pairwise_bars::in_order(&points));
                ordered += usize::from(in_order(&points));
            }
            // Two bars a tenth or a third apart, give or take a quantum, either number the larger.
            for (short, long) in [(9, 10), (3, 4)] {
                let m = 10 * (1 + r.next(50));
                for d in -1..=1 {
                    let text: &&str = r.pick(&numbers);
                    let other: &&str = r.pick(&numbers);
                    let points = [
                        (short * m + d, number(text).expect("a number")),
                        (long * m, number(other).expect("a number")),
                    ];
                    assert_eq!(in_order(&points), pairwise_bars::in_order(&points));
                }
            }
            let labels: Vec<Label> = (0..30)
                .map(|_| {
                    let y0 = edge(&mut r, 40);
                    Label {
                        runs: Vec::new(),
                        x0: 0,
                        y0,
                        x1: 10,
                        y1: y0 + 25 * r.next(8),
                        h: 100,
                        base: y0,
                        text: String::new(),
                    }
                })
                .collect();
            let categories: Vec<Vec<usize>> = (0..r.next(8))
                .map(|_| (0..r.next(3)).map(|_| r.index(labels.len())).collect())
                .collect();
            let heights = Heights::of(&categories, &labels);
            for _ in 0..20 {
                let lo = edge(&mut r, 44) - 50;
                let hi = lo + 25 * r.next(10) - 25;
                let new = heights.at(&categories, (lo, hi)).map(std::ptr::from_ref);
                let old = pairwise_bars::at_height(&categories, &labels, (lo, hi))
                    .map(std::ptr::from_ref);
                assert_eq!(new, old, "round {round}");
                found += usize::from(new.is_some());
            }
        }
        assert!(
            twice > 700 && stacks > 200 && grouped > 80 && ordered > 100 && found > 80,
            "{twice} {stacks} {grouped} {ordered} {found}"
        );
    }

    /// **The chart rule names every chart as reading every bar did**: a legend's swatches, in
    /// colours one, near, a step off near and unknown, beside their names or not; a series' name
    /// beside its bar; a title over a chart, and a panel's; the panel to the right of one — on
    /// pages whose edges stand on a grid of 50 quanta, give or take one, some past where
    /// [`Reach`]'s boxes are built into trees, and some across `2^53`.
    #[test]
    fn the_chart_rule_names_every_chart_as_reading_every_bar_did() {
        let mut r = Rng(0x0bad_5eed_1234_5678);
        let palette = [
            rgb(100, 200, 300),
            rgb(105, 195, 300),
            rgb(106, 200, 300),
            rgb(900, 0, 0),
            Fill {
                components: [100, 200, 300, 0],
                count: 0,
            },
        ];
        let texts = [
            "North",
            "South",
            "12",
            "2019",
            "A.",
            "East West",
            "2020 2021",
        ];
        let (mut named, mut besides, mut titled, mut panels, mut nexts) = (0, 0, 0, 0, 0);
        for round in 0..40 {
            let offset = if round % 4 == 3 {
                (1 << 53) - 100_000
            } else {
                0
            };
            let many = if round % 3 == 2 { 700 } else { 60 };
            let at = |r: &mut Rng| offset + 50 * r.next(400) + r.next(3) - 1;
            let ink: Vec<Bar> = (0..many)
                .map(|_| {
                    let (x0, y0) = (at(&mut r), at(&mut r));
                    let (w, h) = if r.next(2) == 0 {
                        (100 * r.next(26) + r.next(3), 100 * r.next(26) + r.next(3))
                    } else {
                        (1000 + 100 * r.next(60), 300 + 100 * r.next(30))
                    };
                    Bar {
                        rect: QuantRect {
                            x0,
                            y0,
                            x1: x0 + w,
                            y1: y0 + h,
                        },
                        fill: *r.pick(&palette),
                        rounded: r.next(8) == 0,
                    }
                })
                .collect();
            let dots: Vec<Bar> = (0..many / 4)
                .map(|_| {
                    let (x0, y0) = (at(&mut r), at(&mut r));
                    let w = 200 + 100 * r.next(10);
                    Bar {
                        rect: QuantRect {
                            x0,
                            y0,
                            x1: x0 + w,
                            y1: y0 + w,
                        },
                        fill: *r.pick(&palette),
                        rounded: false,
                    }
                })
                .collect();
            let boxes: Vec<(QuantRect, Fill)> = (0..many / 10 + 2)
                .map(|_| {
                    let (x0, y0) = (at(&mut r), at(&mut r));
                    let (w, h) = (2000 + 100 * r.next(80), 2000 + 100 * r.next(80));
                    let b = QuantRect {
                        x0,
                        y0,
                        x1: x0 + w,
                        y1: y0 + h,
                    };
                    (b, *r.pick(&palette))
                })
                .collect();
            let anchors: Vec<QuantRect> = ink
                .iter()
                .map(|b| b.rect)
                .chain(boxes.iter().map(|b| b.0))
                .collect();
            // Labels beside a swatch or a dot, beside a bar, over a bar or a box, or anywhere.
            let mut labels: Vec<Label> = Vec::new();
            let mut flanked: Vec<usize> = Vec::new();
            for k in 0..many {
                let h = *r.pick(&[600, 800, 1000, 0, -10]);
                let wide = 500 + 100 * r.next(30);
                let (x0, cy) = match k % 4 {
                    0 => {
                        let s = if r.next(3) == 0 && !dots.is_empty() {
                            r.pick(&dots).rect
                        } else {
                            r.pick(&ink).rect
                        };
                        let sy = (s.y0 + s.y1).div_euclid(2);
                        (s.x1 + r.upto(2 * h + 2) - 1, sy + r.upto(1202) - 601)
                    }
                    1 => {
                        let n = r.index(ink.len());
                        flanked.push(n);
                        let s = ink[n].rect;
                        let w = s.x1 - s.x0;
                        let any = r.upto(w + 2) - 1;
                        let gap = *r.pick(&[-1, 0, 1, w - 1, w, w + 1, any]);
                        let x0 = if r.next(2) == 0 {
                            s.x0 - gap - wide
                        } else {
                            s.x1 + gap
                        };
                        (x0, s.y0 + r.upto(s.y1 - s.y0 + 200) - 100)
                    }
                    2 => {
                        let a = *r.pick(&anchors);
                        let x0 = a.x0 - wide + r.upto(a.x1 - a.x0 + wide + 2);
                        (x0, a.y0 - r.upto(4 * h + 2) + 1 - 500)
                    }
                    _ => (at(&mut r), at(&mut r)),
                };
                let y0 = cy - 500;
                labels.push(Label {
                    runs: Vec::new(),
                    x0,
                    y0,
                    x1: x0 + wide,
                    y1: y0 + 1000,
                    h,
                    base: y0 + 800 + 50 * r.next(3),
                    text: r.pick(&texts).to_string(),
                });
            }
            let mut reach = Reach::of(&labels, &ink, &dots, &boxes);
            let kept = |p: usize| p % 3 != 0;
            let mut right = RightOf::of(&anchors, kept);
            for _ in 0..30 {
                let fill = *r.pick(&palette);
                let mine: Vec<usize> = (0..ink.len()).filter(|_| r.next(4) == 0).collect();
                let bars = if r.next(3) == 0 {
                    r.pick(&ink).rect
                } else {
                    r.pick(&boxes).0
                };
                let near = QuantRect {
                    x0: bars.x0 - 50 * r.next(40),
                    y0: bars.y0 - 50 * r.next(40),
                    x1: bars.x1 + 50 * r.next(40),
                    y1: bars.y1 + 50 * r.next(40),
                };
                let sorted: Vec<usize> = (0..labels.len()).filter(|_| r.next(5) == 0).collect();
                let used: Vec<usize> = sorted.iter().rev().copied().collect();
                // Held by the reading's own cells, or as panels' titles.
                let (own, taken): (Vec<usize>, Vec<usize>) =
                    sorted.iter().partition(|_| r.next(2) == 0);
                let held = Held {
                    own: &own,
                    taken: &taken,
                };
                let chart = Chart {
                    axis: Axis::Vertical,
                    groups: vec![vec![Column {
                        segs: mine.clone(),
                        lo: 0,
                        hi: 0,
                        base: 0,
                        end: 0,
                    }]],
                    stacked: false,
                    slots: None,
                    by_category: false,
                };
                let old = pairwise_bars::legend(
                    fill,
                    &chart,
                    &labels,
                    &ink,
                    &dots,
                    (bars, near),
                    &boxes,
                    &used,
                    &mut reach,
                );
                let new = legend(
                    fill,
                    &mine,
                    &labels,
                    &ink,
                    &dots,
                    (bars, near),
                    &boxes,
                    held,
                    &mut reach,
                );
                assert_eq!(new, old, "round {round}");
                named += usize::from(new.is_some());

                let columns: Vec<Column> = (0..1 + r.index(3))
                    .map(|_| {
                        let segs: Vec<usize> = (0..1 + r.index(2))
                            .map(|_| {
                                if r.next(2) == 0 {
                                    *r.pick(&flanked)
                                } else {
                                    r.index(ink.len())
                                }
                            })
                            .collect();
                        let b = ink[segs[0]].rect;
                        Column {
                            segs,
                            lo: b.x0,
                            hi: b.x1,
                            base: 0,
                            end: 0,
                        }
                    })
                    .collect();
                let fill = if r.next(2) == 0 {
                    ink[columns[0].segs[0]].fill
                } else {
                    *r.pick(&palette)
                };
                let chart = Chart {
                    axis: Axis::Vertical,
                    groups: columns.chunks(2).map(<[Column]>::to_vec).collect(),
                    stacked: false,
                    slots: None,
                    by_category: false,
                };
                let mine: HashSet<usize> = own.iter().copied().collect();
                let old = pairwise_bars::beside(fill, &chart, &labels, &ink, &used);
                let new = beside(fill, &chart, &labels, &ink, (&mine, &taken), &mut reach);
                assert_eq!(new, old, "round {round}");
                besides += usize::from(!new.is_empty());

                let old = pairwise_bars::title(&labels, bars, &used);
                assert_eq!(title(&labels, bars, &used), old, "round {round}");
                assert_eq!(title_near(&labels, bars, held, &mut reach), old);
                titled += usize::from(old.is_some());

                let rects: Vec<QuantRect> =
                    (0..2 + r.index(3)).map(|_| *r.pick(&anchors)).collect();
                let i = r.index(rects.len());
                let old = pairwise_bars::panel_title(&labels, &rects, i, &used);
                let new = panel_title(
                    &labels,
                    (&rects, &mut across(&rects)),
                    i,
                    &sorted,
                    &mut reach,
                );
                assert_eq!(new, old, "round {round}");
                panels += usize::from(!old.is_empty());

                let last = *r.pick(&anchors);
                let old = pairwise_bars::next_right(&anchors, kept, last);
                assert_eq!(right.next(last), old, "round {round}");
                nexts += usize::from(old.is_some());
            }
        }
        assert!(
            named > 100 && besides > 150 && titled > 100 && panels > 250 && nexts > 400,
            "{named} {besides} {titled} {panels} {nexts}"
        );
    }

    /// A length is the exact integer root on every platform, where a float's can be one off.
    #[test]
    fn a_length_is_the_exact_integer_root() {
        for (dx, dy) in [(3, 4), (-3, 4), (3, -4), (-4, -3)] {
            assert_eq!((hypot_floor(dx, dy), hypot_round(dx, dy)), (5, 5));
        }
        assert_eq!((hypot_floor(0, 0), hypot_round(0, 0)), (0, 0));
        // One less than a perfect square: `(2k², 2k)` spans `√((2k² + 1)² − 1)`. At `k = 2²⁰` the
        // float root `2⁴¹ + 1 − 2⁻⁴²` rounds to `2⁴¹ + 1` before it is cut; the floor is `2⁴¹`.
        let k: i64 = 1 << 20;
        assert_eq!(hypot_floor(2 * k * k, 2 * k), 2 * k * k);
        assert_eq!(hypot_round(2 * k * k, 2 * k), 2 * k * k + 1);
        // Just under a half: `√(n² + n)` is `n + ½ − 1/8n`. At `n = 2³⁰` the float root is `n + ½`,
        // which `f64::round` takes up; the nearest whole number is `n`.
        assert_eq!(hypot_round(1 << 30, 1 << 15), 1 << 30);
        // √20 and √157.
        assert_eq!((hypot_round(4, 2), hypot_round(11, 6)), (4, 13));
        // Past 2⁵³ an `i64` has no `f64`; at the extremes the length saturates.
        assert_eq!(hypot_floor((1 << 53) + 1, 0), (1 << 53) + 1);
        assert_eq!(hypot_floor(i64::MIN, i64::MIN), i64::MAX);
        assert_eq!(hypot_round(i64::MAX, 0), i64::MAX);
    }
}
