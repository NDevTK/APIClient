//! css-multicol-1: a container whose content flows through columns. Between boxes that go across all of them it is one strip, laid out
//! with its breaks where the columns end (`page`), and then cut into a fragment for each (`cut`). In a container that stands in columns
//! itself those are rows, one for each column around it that it goes through.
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

/// A strip as its columns take it: its fragment, and the rows of them.
struct Strip {
    fragment: FragmentId,
    rows: Vec<Row>,
}

/// So many columns beside each other, how high they are, and how high the row is that they make.
#[derive(Clone, Copy)]
struct Row {
    count: u32,
    height: LayoutUnit,
    size: LayoutUnit,
}

/// A column: where it begins in its strip, how high it is, and where it stands in the container, from the place of the strip.
struct Column {
    from: LayoutUnit,
    height: LayoutUnit,
    at: Point,
}

/// The one of a place in the strip.
fn column_of(columns: &[Column], y: LayoutUnit) -> usize {
    let behind = columns.partition_point(|column| column.from <= y);
    behind.saturating_sub(1)
}

/// The room of a strip in the columns around its container: in the one that it begins in, and in the next one.
#[derive(Clone, Copy)]
struct Room {
    first: LayoutUnit,
    then: LayoutUnit,
    /// Nothing is won if it begins in the next.
    is_first: bool,
}

/// What is asked of the columns of a strip: how many they are, how high they are at most, and whether each is filled before the next.
#[derive(Clone, Copy)]
struct Asked {
    count: u32,
    rest: Option<LayoutUnit>,
    is_filled: bool,
    room: Option<Room>,
}

/// How a strip stands in its columns.
enum Stands {
    There(Strip),
    /// It has no room for its beginning in this column around it.
    Pushed,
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

        // The columns that the container itself is in.
        let page = state.broken.page;
        let mut waits = Vec::new();
        let mut found: Vec<(LayoutUnit, Result<Strip, FragmentId>)> = Vec::new();
        let mut down = ZERO;
        let mut open = Strut::default();
        let (mut lack, mut high) = (LayoutUnit::MAX, ZERO);
        let mut forced = Vec::new();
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
                let mut top = down + open.with(own.before).sum();
                if let Some(page) = page {
                    let y = corner[1] + top;
                    if !page.within(y).is_zero() && !page.holds(y, own.size[1]) {
                        top = page.next(y) - corner[1];
                    }
                }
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
            let mut asked = Asked {
                count,
                rest: room.map(|room| room - down),
                is_filled: own.is_filled && at + 1 == kids.len(),
                room: page.map(|page| {
                    let y = corner[1] + down;
                    let is_first = page.is_first && found.is_empty();
                    Room {
                        first: page.high(y) - page.within(y),
                        then: page.high(page.next(y)),
                        is_first: is_first || page.within(y).is_zero(),
                    }
                }),
            };
            let strip = loop {
                match self.strip(&mut waits, *id, space, asked, &mut lack) {
                    Some(Stands::There(strip)) => break strip,
                    None => return Err(waits),
                    Some(Stands::Pushed) if found.is_empty() => {
                        // The container as a whole begins in the next column.
                        let broke = &mut state.broken.broke;
                        (broke.is_pushed, broke.lack) = (true, broke.lack.min(lack));
                        return Ok(corner[1]);
                    }
                    Some(Stands::Pushed) => {
                        let room = asked.room.expect("only that has it go on");
                        down += room.first;
                        asked.rest = asked.rest.map(|rest| rest - room.first);
                        asked.room = Some(Room {
                            first: room.then,
                            is_first: true,
                            ..room
                        });
                    }
                }
            };
            high = high.max(self.get(strip.fragment).broke.high);
            if let ([row], None) = (&strip.rows[..], page) {
                // Forced breaks make more columns than the container has: in a column those behind them go on in the next one.
                let ends = corner[1] + down + row.size;
                let more = row.count.div_ceil(count) - 1;
                forced.extend((0..more).map(|_| [ends; 2]));
            }
            let height = strip.rows.iter().fold(ZERO, |sum, row| sum + row.size);
            found.push((down, Ok(strip)));
            down += height;
        }
        let broke = &mut state.broken.broke;
        broke.lack = broke.lack.min(lack);
        broke.forced = forced;
        broke.tall = high;
        broke.high = high;
        for (number, (top, own)) in found.into_iter().enumerate() {
            let place = [corner[0], corner[1] + top];
            let mut made = Vec::new();
            match own {
                Err(fragment) => {
                    let (node, own) = (contents.get(kids[number]), self.get(fragment));
                    let left = left_of(&node.style, own.size[0], whole, (None, is_rtl));
                    let place = [corner[0] + left, place[1]];
                    made.push((place, fragment));
                }
                Ok(strip) => {
                    let left = |column: u32| {
                        let by = (whole + gap).share(column, count);
                        if is_rtl { whole - width - by } else { by }
                    };
                    let (mut from, mut top) = (ZERO, ZERO);
                    let mut columns = Vec::new();
                    for row in &strip.rows {
                        for column in 0..row.count {
                            columns.push(Column {
                                from,
                                // What is out of the flow would stand in the column that it is in.
                                height: row.height.max(LayoutUnit::LEAST),
                                at: [left(column), top],
                            });
                            from += row.height;
                        }
                        top += row.size;
                    }
                    let all = self.cut_strip(contents, kids[number], &strip, &columns);
                    for loose in &self.get(strip.fragment).loose {
                        let column = &columns[column_of(&columns, loose.stand.at[1])];
                        let by = [
                            place[0] + column.at[0],
                            place[1] + column.at[1] - column.from,
                        ];
                        state.loose.push(loose.within(number as u32, by));
                    }
                    let mut all = columns.iter().zip(all);
                    let mut top = ZERO;
                    for own in &strip.rows {
                        let parts = all.by_ref().take(own.count as usize);
                        let parts = parts.map(|(column, id)| ([column.at[0], ZERO], id));
                        let parts: Vec<(Point, FragmentId)> = parts.collect();
                        let mut row = Fragment::of_kids([whole, own.size], Vec::new());
                        row.reach = parts.iter().fold(Extent::default(), |was, (at, id)| {
                            was.with(*at, self.get(*id).extent())
                        });
                        let first = parts.first();
                        row.baselines = first.map_or([None; 2], |(_, id)| self.get(*id).baselines);
                        row.asks_height = self.get(strip.fragment).asks_height;
                        row.parts = Parts::Columns(parts);
                        made.push(([place[0], place[1] + top], self.keep(row)));
                        top += own.size;
                    }
                }
            };
            for (at, id) in made {
                state.kids.push((at, Some(id)));
                state.numbers.push(number as u32);
                let own = self.get(id);
                state.reaches(at, own.extent());
                let [first, last] = own.baselines.map(|of| of.map(|baseline| at[1] + baseline));
                state.baselines = [state.baselines[0].or(first), last.or(state.baselines[1])];
            }
        }
        if state.kids.len() == kids.len() {
            state.numbers.clear();
        }
        let end = corner[1] + down + open.sum();
        state.broken.broke.deep = end;
        Ok(end)
    }

    /// How far down the last box of a strip ends, where its margin is no part of a column.
    fn end_of(&self, own: &Fragment) -> LayoutUnit {
        let kids = own.kids().iter();
        let ends = kids.filter_map(|(at, id)| Some(at[1] + self.get((*id)?).size[1]));
        ends.max().unwrap_or(own.size[1]).max(own.broke.deep)
    }

    /// §7 Filling Columns: how high the columns of a strip are, with its fragment in such. None where it is laid out first. `lack`: by how
    /// much more room it would have broken later in the column around it.
    fn strip(
        &self,
        waits: &mut Vec<Frame>,
        id: BoxId,
        space: Space,
        asked: Asked,
        lack: &mut LayoutUnit,
    ) -> Option<Stands> {
        let count = asked.count;
        // A column is a pixel high at least, as in Chrome 159.
        let one = LayoutUnit::whole(1);
        let nearest = asked.room.map(|room| room.first);
        let left = asked.rest.into_iter().chain(nearest).min();
        let left = left.map(LayoutUnit::or_zero);
        let rest = left.map(|rest| rest.max(one));
        let flat = self.wanted(waits, id, space)?;
        let own = self.get(flat);
        let (whole, forced) = (self.end_of(own), &own.broke.forced);
        let runs = forced.len() as u32 + 1;
        let is_one = forced.is_empty() && rest.is_none_or(|rest| whole <= rest);
        let there =
            |fragment: FragmentId, rows: Vec<Row>| Some(Stands::There(Strip { fragment, rows }));
        if is_one && (asked.is_filled || count == 1) || whole.is_zero() {
            let row = Row {
                count: 1,
                height: whole,
                size: if whole.is_zero() { whole } else { own.size[1] },
            };
            return there(flat, vec![row]);
        }
        let mut height = match rest.filter(|_| asked.is_filled) {
            Some(rest) => rest,
            // css-multicol-1 §7.1: without a height nothing ends a column but a forced break, and none is balanced.
            None => {
                let count = if asked.is_filled { runs } else { count };
                least(own.size[1], forced, count)
                    .max(own.broke.tall)
                    .max(one)
            }
        };
        height = rest.map_or(height, |rest| height.min(rest));
        let is_first = asked.room.is_none_or(|room| room.is_first);
        let none = [(0, ZERO); 2];
        loop {
            let page = Some(Page::new(height, none, is_first));
            let fragment = self.wanted(waits, id, Space { page, ..space })?;
            let own = self.get(fragment);
            let columns = self.end_of(own).count_up(height);
            let is_most = rest.is_some_and(|rest| height >= rest);
            // Each forced break has a column behind it, be there room or not.
            let is_pushed = own.broke.is_pushed && !is_first;
            let is_fine = columns <= count.max(runs) && !own.broke.is_bad && !is_pushed;
            if is_fine || is_most || own.broke.lack == LayoutUnit::MAX {
                if is_pushed {
                    *lack = own.broke.lack.min(*lack);
                    return Some(Stands::Pushed);
                }
                let row = Row {
                    count: columns.max(1),
                    height,
                    // Where nothing is left the row has no height, though its columns have.
                    size: left.map_or(height, |left| height.min(left)),
                };
                let goes_on = |room: &Room| asked.rest.is_none_or(|rest| rest > room.first);
                return match asked.room.filter(goes_on) {
                    Some(room) if columns > count => {
                        *lack = own.broke.lack.min(*lack);
                        self.rows(waits, (id, space), asked, room)
                    }
                    _ => there(fragment, vec![row]),
                };
            }
            let more = own.broke.lack;
            debug_assert!(
                more > ZERO,
                "a break lacks some height: {more:?} of {height:?}"
            );
            height += more;
            height = rest.map_or(height, |rest| height.min(rest));
        }
    }

    /// css-break-3 §4 of a strip whose container goes on in the next column around it: rows as high as the room there, and one that has the
    /// rest, in which the columns are balanced.
    fn rows(
        &self,
        waits: &mut Vec<Frame>,
        (id, space): (BoxId, Space),
        asked: Asked,
        room: Room,
    ) -> Option<Stands> {
        let (count, one) = (asked.count, LayoutUnit::whole(1));
        let first = room.first.max(one);
        let lay = |waits: &mut Vec<Frame>, others: [(u32, LayoutUnit); 2], height: LayoutUnit| {
            let page = Some(Page::new(height, others, room.is_first));
            self.wanted(waits, id, Space { page, ..space })
        };
        // How many columns there are behind those of the rows before, and how far down the last of them goes.
        let behind = |own: &Fragment, before: [(u32, LayoutUnit); 2], height: LayoutUnit| {
            let begins = before.iter().map(|(count, height)| height.of_many(*count));
            let left = self.end_of(own) - begins.fold(ZERO, |a, b| a + b);
            (left.count_up(height), left)
        };
        let before = [(count, first), (0, ZERO)];
        let own = self.get(lay(waits, before, room.then)?);
        if own.broke.is_pushed && !room.is_first {
            return Some(Stands::Pushed);
        }
        let (columns, _) = behind(own, before, room.then);
        let rest = asked.rest.map(|rest| rest - first);
        let most = rest.map_or(u32::MAX, |rest| rest.count_up(room.then).max(1));
        let between = columns.div_ceil(count).clamp(1, most) - 1;
        let before = [(count, first), (count * between, room.then)];
        let left = rest.map(|rest| rest - room.then.of_many(between));
        let high = left.map_or(room.then, |left| left.min(room.then)).max(one);
        let mut fragment = lay(waits, before, high)?;
        let (mut columns, left) = behind(self.get(fragment), before, high);
        let mut height = high;
        if !asked.is_filled {
            // In a column that has all of it nothing is lost to breaks.
            let all = self.end_of(self.get(fragment)).max(one);
            let (_, left) = behind(self.get(lay(waits, before, all)?), before, all);
            height = left.over_up(count).max(one).min(high);
            loop {
                fragment = lay(waits, before, height)?;
                let own = self.get(fragment);
                (columns, _) = behind(own, before, height);
                let is_fine = columns <= count && !own.broke.is_bad;
                if is_fine || height >= high || own.broke.lack == LayoutUnit::MAX {
                    break;
                }
                height = (height + own.broke.lack).min(high);
            }
        } else if columns <= 1 && asked.rest.is_none() {
            height = left.max(one).min(high);
        }
        let of = |height: LayoutUnit| Row {
            count,
            height,
            size: height,
        };
        let mut rows = vec![of(first)];
        rows.extend((0..between).map(|_| of(room.then)));
        rows.push(Row {
            count: columns.max(1),
            ..of(height)
        });
        Some(Stands::There(Strip { fragment, rows }))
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
