//! css-multicol-1: a container whose content flows through columns. Between boxes that go across all of them it is one strip, laid out
//! with its breaks where the columns end (`page`), and then cut into a fragment for each (`cut`).
//!
//! Residual. Not covered: `column-height` and `column-wrap`, and a box that spans all and is no child of the container. The next diffs
//! build: rows of columns, and a strip that ends within a box. Absence shows as: a heading in a `section` that stands in one column.

mod cut;
pub mod page;
pub mod style;

use crate::flow::{Frame, Layouter, Set, Space, State, left_of};
use crate::fragment::{Extent, Fragment, FragmentId, Parts, Point, Strut};
use crate::store::{BoxId, Contents};
use crate::unit::LayoutUnit;
use page::Page;
use style::ColumnStyle;

const ZERO: LayoutUnit = LayoutUnit::ZERO;

/// A strip as its columns take it: its fragment, how high they are, how many there are, and how high a row they make.
struct Strip {
    fragment: FragmentId,
    height: LayoutUnit,
    count: u32,
    row: LayoutUnit,
}

/// §7.2: the least height by which so many columns have all, for a strip that breaks at some places in any case.
fn least(whole: LayoutUnit, forced: &[[LayoutUnit; 2]], count: u32) -> LayoutUnit {
    let ends = forced.iter().map(|ends| ends[0]).chain([whole]);
    let begins = [ZERO].into_iter().chain(forced.iter().map(|ends| ends[1]));
    let mut runs: Vec<(LayoutUnit, u32)> = begins.zip(ends).map(|(a, b)| (b - a, 1)).collect();
    // Each column that is left goes to the run whose columns are the highest.
    for _ in runs.len()..(count as usize).min(runs.len().max(1) * 64) {
        let highest = runs.iter_mut().max_by_key(|run| run.0.over_up(run.1));
        highest.expect("there is one").1 += 1;
    }
    let heights = runs.iter().map(|(height, count)| height.over_up(*count));
    heights.max().unwrap_or(ZERO)
}

impl Layouter {
    /// Puts the columns and what spans them into a container's `state`: how far down they go, or the frames that are to run first.
    pub(crate) fn columns(
        &mut self,
        contents: &Contents,
        state: &mut State,
        kids: &[BoxId],
        is_rtl: bool,
    ) -> Result<LayoutUnit, Vec<Frame>> {
        let style = state.style.clone();
        let own: &ColumnStyle = style.columns.as_deref().expect("it has columns");
        let whole = state.inner.width;
        let gap = own.gap.get(whole).or_zero();
        let (count, width) = own.used(whole, gap);
        let known = state.inner.height;
        let room = known.or_else(|| state.most_inner());
        let corner = [
            state.edges[crate::style::LEFT],
            state.edges[crate::style::TOP],
        ];

        let mut waits = Vec::new();
        let mut found: Vec<(LayoutUnit, Result<Strip, FragmentId>)> = Vec::new();
        let mut down = ZERO;
        let mut open = Strut::default();
        for (at, id) in kids.iter().enumerate() {
            let node = contents.get(*id);
            if node.style.breaks.spans {
                let space = Space {
                    fits: false,
                    ..state.inner
                };
                let Some(fragment) = self.wanted(&mut waits, *id, space) else {
                    return Err(waits);
                };
                let own = self.get(fragment);
                let top = down + open.with(own.before).sum();
                found.push((top, Err(fragment)));
                down = top + own.size[1];
                open = own.behind;
                continue;
            }
            down += open.sum();
            open = Strut::default();
            // Percentages of a height are of the container's.
            let space = Space {
                width,
                fits: false,
                sets: [Set::Own; 2],
                ..state.inner
            };
            let rest = room.map(|room| room - down);
            let is_filled = own.is_filled && at + 1 == kids.len();
            let strip = match self.strip(&mut waits, *id, space, count, rest, is_filled) {
                Some(strip) => strip,
                None => return Err(waits),
            };
            let row = strip.row;
            found.push((down, Ok(strip)));
            down += row;
        }
        for (at, (top, own)) in found.into_iter().enumerate() {
            let place = [corner[0], corner[1] + top];
            let fragment = match own {
                Err(fragment) => {
                    let (style, own) = (&contents.get(kids[at]).style, self.get(fragment));
                    let left = left_of(style, own.size[0], whole, is_rtl);
                    let place = [corner[0] + left, place[1]];
                    state.kids.push((place, Some(fragment)));
                    fragment
                }
                Ok(strip) => {
                    let left = |number: usize| {
                        let by = (whole + gap).share(number as u32, count);
                        if is_rtl { whole - width - by } else { by }
                    };
                    let lefts: Vec<LayoutUnit> = (0..strip.count as usize).map(left).collect();
                    let all = self.cut_strip(contents, kids[at], &strip, &lefts);
                    let columns = lefts.iter().map(|left| [*left, ZERO]);
                    let columns: Vec<(Point, FragmentId)> = columns.zip(all).collect();
                    // What is out of the flow would stand in the column that it is in.
                    let height = strip.height.max(LayoutUnit::LEAST);
                    for loose in &self.get(strip.fragment).loose {
                        let y = loose.stand.at[1];
                        let number = (y.count_of(height) as usize).min(columns.len() - 1);
                        let by = [
                            place[0] + lefts[number],
                            place[1] - height.of_many(number as u32),
                        ];
                        state.loose.push(loose.within(at as u32, by));
                    }
                    let mut row = Fragment::of_kids([whole, strip.row], Vec::new());
                    row.reach = columns.iter().fold(Extent::default(), |was, (at, id)| {
                        was.with(*at, self.get(*id).extent())
                    });
                    row.baselines = columns
                        .first()
                        .map_or([None; 2], |(_, id)| self.get(*id).baselines);
                    row.asks_height = self.get(strip.fragment).asks_height;
                    row.parts = Parts::Columns(columns);
                    let row = self.keep(row);
                    state.kids.push((place, Some(row)));
                    row
                }
            };
            let own = self.get(fragment);
            let (at, _) = state.kids[at];
            state.reaches(at, own.extent());
            let [first, last] = own.baselines.map(|of| of.map(|baseline| at[1] + baseline));
            state.baselines = [state.baselines[0].or(first), last.or(state.baselines[1])];
        }
        Ok(corner[1] + down + open.sum())
    }

    /// §7 Filling Columns: how high the columns of a strip are, with its fragment in such. None where it is laid out first.
    fn strip(
        &self,
        waits: &mut Vec<Frame>,
        id: BoxId,
        space: Space,
        count: u32,
        rest: Option<LayoutUnit>,
        is_filled: bool,
    ) -> Option<Strip> {
        // A column is a pixel high at least, as in Chrome 159.
        let one = LayoutUnit::whole(1);
        let left = rest.map(LayoutUnit::or_zero);
        let rest = rest.map(|rest| rest.max(one));
        let flat = self.wanted(waits, id, space)?;
        let own = self.get(flat);
        // What is behind the last box, as its margin, is no part of a column.
        let end = |own: &Fragment| {
            let kids = own.kids().iter();
            let ends = kids.filter_map(|(at, id)| Some(at[1] + self.get((*id)?).size[1]));
            ends.max().unwrap_or(own.size[1])
        };
        let (whole, forced) = (end(own).max(own.broke.deep), &own.broke.forced);
        let runs = forced.len() as u32 + 1;
        let is_one = forced.is_empty() && rest.is_none_or(|rest| whole <= rest);
        if is_one && (is_filled || count == 1) || whole.is_zero() {
            return Some(Strip {
                fragment: flat,
                height: whole,
                count: 1,
                row: if whole.is_zero() { whole } else { own.size[1] },
            });
        }
        let mut height = match rest.filter(|_| is_filled) {
            Some(rest) => rest,
            // css-multicol-1 §7.1: without a height nothing ends a column but a forced break, and none is balanced.
            None => {
                let count = if is_filled { runs } else { count };
                least(own.size[1], forced, count)
                    .max(own.broke.tall)
                    .max(one)
            }
        };
        height = rest.map_or(height, |rest| height.min(rest));
        loop {
            let page = Some(Page::new(height));
            let id = self.wanted(waits, id, Space { page, ..space })?;
            let own = self.get(id);
            let whole = end(own).max(own.broke.deep);
            let columns = whole.count_up(height);
            let lack = own.broke.lack;
            let is_most = rest.is_some_and(|rest| height >= rest);
            // Each forced break has a column behind it, be there room or not.
            let is_fine = columns <= count.max(runs) && !own.broke.is_bad;
            if is_fine || is_most || lack == LayoutUnit::MAX {
                return Some(Strip {
                    fragment: id,
                    height,
                    count: columns.max(1),
                    // Where nothing is left the row has no height, though its columns have.
                    row: left.map_or(height, |left| height.min(left)),
                });
            }
            debug_assert!(
                lack > ZERO,
                "a break lacks some height: {lack:?} of {height:?}"
            );
            height += lack;
            height = rest.map_or(height, |rest| height.min(rest));
        }
    }

    /// §3.4 and css-sizing-3 §5: how wide a container is with each line cut where it may be, and with none.
    pub(crate) fn column_widths(
        &self,
        contents: &Contents,
        id: BoxId,
        kids: &[BoxId],
    ) -> Result<Point, Vec<Frame>> {
        let node = contents.get(id);
        let own: &ColumnStyle = node.style.columns.as_deref().expect("it has columns");
        let mut waits = Vec::new();
        let (mut within, mut across) = ([ZERO; 2], [ZERO; 2]);
        for kid in kids {
            let Some(widths) = self.contribution(&mut waits, contents, *kid) else {
                continue;
            };
            let to = match contents.get(*kid).style.breaks.spans {
                true => &mut across,
                false => &mut within,
            };
            *to = [0, 1].map(|end: usize| to[end].max(widths[end]));
        }
        if !waits.is_empty() {
            return Err(waits);
        }
        // As in Chrome 159: columns that say how wide they are may be as narrow as their content, and one alone.
        let one = match own.width {
            Some(width) => [within[0].min(width), within[1].max(width)],
            None => within,
        };
        let gap = own.gap.get(ZERO).or_zero();
        let many = |one: LayoutUnit| match own.count {
            Some(count) => one.of_many(count) + gap.of_many(count - 1),
            None => one,
        };
        let least = if own.width.is_some() {
            one[0]
        } else {
            many(one[0])
        };
        Ok([least.max(across[0]), many(one[1]).max(across[1])])
    }
}
