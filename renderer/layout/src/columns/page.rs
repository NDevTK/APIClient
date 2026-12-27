//! css-break-3 §4 Rules for Breaking: a box in columns is laid out down through them as if they stood one below the other, and what is not
//! to be cut goes on to the next one.
//!
//! Residual. Not covered: a float among lines, and lines beside a float that goes on in the next column; a break among the lines of what
//! is above one that `break-before: avoid` keeps with it; and what is broken in a flex or a grid container, in a row of a table, or in a block
//! that an inline box is around. The next diffs build: lines that are broken with their columns, and the breaks of each of those. Absence shows as: such a one that is cut through a line, or that begins in the next column though a part of
//! it would have had room.

use super::style::Join;
use crate::flow::{State, margin};
use crate::fragment::{Fragment, Line, Point};
use crate::style::{BOTTOM, Overflow, TOP};
use crate::tree::{BoxNode, Content};
use crate::unit::LayoutUnit;

const ZERO: LayoutUnit = LayoutUnit::ZERO;

/// The columns that a box is laid out through: how high each is, and how far down in one the box begins.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Page {
    /// Of those that come behind the others.
    height: LayoutUnit,
    /// How many are of another height before them, from the one on that the box begins in, and of which: columns that stand in columns go
    /// on in the next of these, where they have more room, and less in the last.
    others: [(u32, LayoutUnit); 2],
    pub at: LayoutUnit,
    /// Only the edges of boxes around it are above it in its column, so that nothing is won if it goes to the next.
    pub is_first: bool,
    /// How much stays below it that ends with it: the edges of boxes that it is the last in.
    pub below: LayoutUnit,
    /// Something is above it in the lowest box of these that has an edge below.
    pub is_behind: bool,
    /// It stays with what is above it, though fewer lines than its orphans stand there: §4.4, by which such a break is a better one.
    pub keeps: bool,
}

/// A place in the columns: how many it is behind that the box begins in, how far down in its own it is, and how high that is.
struct Spot {
    number: u32,
    within: LayoutUnit,
    height: LayoutUnit,
    is_last: bool,
}

impl Page {
    pub fn new(height: LayoutUnit, others: [(u32, LayoutUnit); 2], is_first: bool) -> Page {
        Page {
            height,
            others,
            at: ZERO,
            is_first,
            below: ZERO,
            is_behind: false,
            keeps: false,
        }
    }

    fn spot(self, y: LayoutUnit) -> Spot {
        let (mut left, mut number) = (self.at + y, 0);
        for (count, height) in self.others {
            let all = height.of_many(count);
            if left < all {
                return Spot {
                    number: number + left.count_of(height),
                    within: left.rest_of(height),
                    height,
                    is_last: false,
                };
            }
            (left, number) = (left - all, number + count);
        }
        Spot {
            number: number + left.count_of(self.height),
            within: left.rest_of(self.height),
            height: self.height,
            is_last: true,
        }
    }

    /// The columns for something in the box that is so far down.
    fn from(self, y: LayoutUnit) -> Page {
        let spot = self.spot(y);
        let mut gone = spot.number;
        let others = self.others.map(|(count, height)| {
            let own = gone.min(count);
            gone -= own;
            (count - own, height)
        });
        Page {
            others,
            at: spot.within,
            ..self
        }
    }

    /// Whether something that nothing in the box is above, so far down, has nothing to win in the next column. At the very place where the box
    /// begins that is as with the box, which may be the beginning of columns that stand in another one.
    fn begins(self, y: LayoutUnit) -> bool {
        self.is_first || !(self.at + y).is_zero() && self.within(y).is_zero()
    }

    /// How high the column of a place is.
    pub fn high(self, y: LayoutUnit) -> LayoutUnit {
        self.spot(y).height
    }

    /// Whether the edges of the box end behind the column that it begins in, though another could have had it from the beginning.
    fn parts(self, edge: LayoutUnit) -> bool {
        !self.is_first && !edge.is_zero() && self.at + edge >= self.high(ZERO)
    }

    /// Where a column begins for what comes first in the box, behind such an edge, if the one that the box begins in has ended there. As
    /// in Chrome 159 a margin is cut off by that and an edge is not.
    fn lead(self, y: LayoutUnit, edge: LayoutUnit) -> Option<LayoutUnit> {
        let height = self.high(ZERO);
        if !self.is_first || self.at + y < height {
            return None;
        }
        Some(match self.at + edge < height {
            true => self.next(edge),
            false => self.end(edge),
        })
    }

    /// The number of the column that something ends in, which ends so far down.
    fn ends_in(self, y: LayoutUnit) -> u32 {
        let spot = self.spot(y);
        spot.number + u32::from(!spot.within.is_zero())
    }

    /// How far down in its column a place is, which is so far down from the box's corner.
    pub fn within(self, y: LayoutUnit) -> LayoutUnit {
        self.spot(y).within
    }

    /// Where the column begins that comes after the one of a place.
    pub fn next(self, y: LayoutUnit) -> LayoutUnit {
        let spot = self.spot(y);
        y - spot.within + spot.height
    }

    /// Where the column ends that something above a place is in: at the place, if one begins there.
    pub fn end(self, y: LayoutUnit) -> LayoutUnit {
        match self.within(y).is_zero() {
            true => y,
            false => self.next(y),
        }
    }

    pub fn holds(self, y: LayoutUnit, height: LayoutUnit) -> bool {
        let spot = self.spot(y);
        spot.within + height <= spot.height
    }

    /// By how much what is so high from a place on goes over the end of its column.
    pub fn over(self, y: LayoutUnit, height: LayoutUnit) -> LayoutUnit {
        let spot = self.spot(y);
        spot.within + height - spot.height
    }
}

/// What a box knows of its breaks.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Broke {
    /// Its first part had no room where it begins, so that the box as a whole begins in the next column.
    pub is_pushed: bool,
    /// It breaks where it should not, in columns whose height is not settled.
    pub is_bad: bool,
    /// By how much higher columns the first of the breaks would not have come.
    pub lack: LayoutUnit,
    /// How far down what it has in the flow goes, which may be further than the box.
    pub deep: LayoutUnit,
    /// How high the highest thing in it is that is not to be cut.
    pub tall: LayoutUnit,
    /// The same without the lines that stay together: all that columns ask of others which stand in them, as in Chrome 159.
    pub high: LayoutUnit,
    /// Where it breaks in columns of any height: where what is above ends with its margin, and where what is below begins with its own.
    pub forced: Vec<[LayoutUnit; 2]>,
    /// What its first and its last child say of the places before and behind it.
    pub before: Join,
    pub after: Join,
}

impl Broke {
    /// By how much more what is at a place would have had room. Columns whose height is settled get no higher.
    pub fn lacks(&mut self, page: Page, y: LayoutUnit, more: LayoutUnit) {
        if more > ZERO && page.spot(y).is_last {
            self.lack = self.lack.min(more);
        }
    }

    /// It breaks where it should not, at a place, which counts where higher columns are asked for.
    pub fn breaks(&mut self, page: Page, y: LayoutUnit, is_bad: bool) {
        self.is_bad |= is_bad && page.spot(y).is_last;
    }
}

impl Default for Broke {
    fn default() -> Broke {
        Broke {
            is_pushed: false,
            is_bad: false,
            lack: LayoutUnit::MAX,
            deep: ZERO,
            tall: ZERO,
            high: ZERO,
            forced: Vec::new(),
            before: Join::Free,
            after: Join::Free,
        }
    }
}

/// §4.1 Possible Break Points: how a box may be cut.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Free,
    /// Where nothing else is left.
    Avoids,
    /// Only where it is higher than a column.
    Solid,
    /// Not even then.
    Whole,
}

pub fn kind(node: &BoxNode) -> Kind {
    let style = &node.style;
    let is_clipped = |of: &Overflow| !matches!(of, Overflow::Visible | Overflow::Clip);
    match &node.content {
        Content::Replaced(..) => Kind::Whole,
        _ if style.overflow.iter().any(is_clipped) || style.is_alone => Kind::Whole,
        Content::Flex(_) | Content::Grid(_) | Content::Fieldset(_) => Kind::Solid,
        // What a container for size queries lays out so.
        Content::Later(_)
            if style.flex.is_some()
                || style.grid.is_some()
                || style.columns.is_some()
                || style.inside.is_some() =>
        {
            Kind::Solid
        }
        _ if style.breaks.avoids => Kind::Avoids,
        _ => Kind::Free,
    }
}

/// How the children of a box stand in columns so far.
#[derive(Default)]
pub struct Broken {
    pub page: Option<Page>,
    pub broke: Broke,
    /// Where the child begins that is laid out for columns now.
    asked: Option<LayoutUnit>,
    /// How high it is without them.
    flat: LayoutUnit,
    /// It was asked with `Page::keeps`.
    keeps: bool,
    /// The children in the flow with a height: their numbers, where they begin, and whether no break is to be before them.
    placed: Vec<(usize, LayoutUnit, bool)>,
}

/// What comes next for a child that has a fragment.
pub enum Turn {
    /// It stands so far down. Behind a break it is said where what comes next begins.
    Place(LayoutUnit, Option<LayoutUnit>),
    /// It is laid out for the columns first.
    Ask(Page),
    /// The child of this number is to begin a column, for which its container begins anew.
    Begins(usize),
}

impl State {
    /// Where a child goes that would stand so far down. `starts`: those that are known to begin a column.
    pub(crate) fn turn(
        &mut self,
        node: &BoxNode,
        kid: &Fragment,
        [number, count]: [usize; 2],
        would: LayoutUnit,
        starts: &[usize],
    ) -> Turn {
        let is_first = self.broken.placed.is_empty();
        let below = self.edges[BOTTOM];
        let (kind, breaks) = (kind(node), node.style.breaks);
        let height = kid.size[1];
        let [tall, high] = match kind {
            Kind::Free => [kid.broke.tall, kid.broke.high],
            _ => [height; 2],
        };
        let join = self.broken.broke.after;
        let join = join.with(breaks.before).with(kid.broke.before);
        let end = self.down;
        let broken = &mut self.broken;
        broken.broke.tall = broken.broke.tall.max(tall);
        broken.broke.high = broken.broke.high.max(high);
        let Some(page) = broken.page else {
            if !is_first && join == Join::Always {
                let below = would - kid.before.sum();
                broken.broke.forced.push([end + self.open.sum(), below]);
            }
            let forced = kid.broke.forced.iter().map(|ends| ends.map(|y| would + y));
            broken.broke.forced.extend(forced);
            return Turn::Place(would, None);
        };
        broken.broke.is_bad |= kid.broke.is_bad && !kid.broke.is_pushed;
        match broken.asked {
            // One that is not to break asks for the room that it has as a whole.
            Some(asked) if kind == Kind::Avoids => {
                let over = page.over(asked, broken.flat);
                broken.broke.lacks(page, asked, over);
            }
            _ => broken.broke.lack = broken.broke.lack.min(kid.broke.lack),
        }
        let mut top = would;
        let is_last = number + 1 == count;
        // The margin behind the last child is in the box where an edge ends it.
        let is_behind = !is_first || below.is_zero() && page.is_behind;
        let below = match page.below + below {
            ZERO => ZERO,
            below => below + margin(&node.style, BOTTOM, self.inner.width),
        };
        let whole = |top: LayoutUnit| Page {
            is_first: match is_first && top == would {
                true => page.begins(top),
                false => page.within(top).is_zero(),
            },
            below: if is_last { below } else { ZERO },
            is_behind,
            keeps: page.keeps && is_first && top == would,
            ..page.from(top)
        };
        let high = height + whole(top).below;
        match broken.asked.take() {
            Some(asked) if !kid.broke.is_pushed || whole(asked).is_first => {
                return self.placing(asked, would, is_first, height);
            }
            Some(asked) => {
                top = asked;
                let stays = whole(top).keeps || broken.keeps;
                if join == Join::Avoid && !is_first && !stays {
                    if let Some(start) = broken.pulled(page, (number, end), join, starts) {
                        return Turn::Begins(start);
                    }
                    broken.asked = Some(top);
                    broken.keeps = true;
                    return Turn::Ask(Page {
                        keeps: true,
                        ..whole(top)
                    });
                }
            }
            None => {
                // §4.2: a margin that a break is in ends there.
                let edge = page.end(end);
                let is_start = join == Join::Always || starts.contains(&number);
                if is_first && let Some(lead) = page.lead(top, self.edges[TOP]) {
                    broken.broke.breaks(page, ZERO, true);
                    let over = page.at + top + tall - page.high(ZERO);
                    broken.broke.lacks(page, ZERO, over.max(LayoutUnit::LEAST));
                    top = lead;
                }
                if !is_first && (is_start || top > edge) {
                    // §5.2: the one behind a forced break stays.
                    top = match join {
                        Join::Always => edge + kid.before.sum(),
                        _ => edge,
                    };
                }
                if is_first && page.parts(top) {
                    // §4.1 "Class C": no break is between the edges of a box and what begins with them.
                    broken.broke.is_pushed = true;
                    broken.broke.lacks(page, ZERO, tall);
                }
                let is_natural = !is_first && !is_start && page.within(top).is_zero();
                if is_natural {
                    broken.broke.lacks(page, top - LayoutUnit::LEAST, tall);
                }
                if is_natural && let Some(start) = broken.pulled(page, (number, end), join, starts)
                {
                    return Turn::Begins(start);
                }
                let is_bad = is_natural && join == Join::Avoid;
                broken.broke.breaks(page, top - LayoutUnit::LEAST, is_bad);
                broken.flat = height;
                let deep = match kind {
                    Kind::Free => high.max(kid.broke.deep),
                    _ => high,
                };
                if page.holds(top, deep) && kid.broke.forced.is_empty() {
                    return self.placing(top, would, is_first, height);
                }
                if kind == Kind::Free {
                    broken.asked = Some(top);
                    return Turn::Ask(whole(top));
                }
                let own = if page.holds(top, height) {
                    high
                } else {
                    height
                };
                broken.broke.lacks(page, top, page.over(top, own));
            }
        }
        if !whole(top).is_first {
            if let Some(start) = broken.pulled(page, (number, end), join, starts) {
                return Turn::Begins(start);
            }
            broken.broke.breaks(page, top, join == Join::Avoid);
            top = page.next(top);
        } else if !page.within(top).is_zero()
            && (kind == Kind::Whole || kind == Kind::Solid && height <= page.high(top))
        {
            // Between the edges of the boxes around it and itself is the last place of all for a break.
            broken.broke.breaks(page, top, true);
            top = page.next(top);
        }
        if kind == Kind::Whole
            || page.holds(top, height) && kid.broke.forced.is_empty() && !kid.broke.is_pushed
        {
            let turn = self.placing(top, would, is_first, height);
            return match height > page.high(top) {
                // As in Chrome 159 what is behind such a one begins a column.
                true => Turn::Place(top, Some(page.next(top))),
                false => turn,
            };
        }
        let is_bad = kind != Kind::Free && kid.broke.forced.is_empty();
        broken.broke.breaks(page, top, is_bad);
        broken.asked = Some(top);
        Turn::Ask(whole(top))
    }

    /// As in `Turn::Place`. What nothing is before goes to the next column with the box around it.
    fn placing(
        &mut self,
        top: LayoutUnit,
        would: LayoutUnit,
        is_first: bool,
        height: LayoutUnit,
    ) -> Turn {
        self.broken.broke.is_pushed |= is_first && top != would;
        let is_whole = self.broken.page.is_none_or(|page| height <= page.high(top));
        Turn::Place(top, (top != would || !is_whole).then_some(top + height))
    }

    /// Notes a child that has its place.
    pub(crate) fn placed(
        &mut self,
        node: &BoxNode,
        kid: &Fragment,
        number: usize,
        top: LayoutUnit,
    ) {
        let (breaks, broken) = (node.style.breaks, &mut self.broken);
        broken.keeps = false;
        let before = breaks.before.with(kid.broke.before);
        let join = broken.broke.after.with(before);
        if broken.placed.is_empty() {
            broken.broke.before = before;
        }
        broken.broke.after = breaks.after.with(kid.broke.after);
        let deep = match kind(node) {
            Kind::Whole => kid.size[1],
            _ => kid.size[1].max(kid.broke.deep),
        };
        broken.broke.deep = broken.broke.deep.max(top + deep);
        if !kid.is_through {
            broken.placed.push((number, top, join == Join::Avoid));
        }
    }

    /// Moves lines to the columns that they have room in: by how much more they are high together. §3.3 `orphans` and `widows`.
    pub(crate) fn break_lines(
        &mut self,
        lines: &mut [Line],
        corner: Point,
        [orphans, widows]: [u32; 2],
    ) -> LayoutUnit {
        let broken = &mut self.broken;
        let tall = lines.iter().map(|line| line.height).max();
        broken.broke.high = broken.broke.high.max(tall.unwrap_or(ZERO));
        // Those that stay together at the beginning, and of the others at the end.
        let (first, rest) = lines.split_at(lines.len().min(orphans as usize));
        let last = &rest[rest.len().saturating_sub(widows as usize)..];
        let high = |of: &[Line]| of.iter().fold(ZERO, |all, line| all + line.height);
        let tall = tall.unwrap_or(ZERO).max(high(first)).max(high(last));
        broken.broke.tall = broken.broke.tall.max(tall);
        let height = lines.last().map_or(ZERO, |line| line.top + line.height);
        broken.broke.deep = corner[1] + height;
        let Some(page) = broken.page else {
            return ZERO;
        };
        let edge = self.edges[BOTTOM];
        let below = page.below + edge;
        let count = lines.len();
        // §4.1 "Class C": no break is between the edges of a box and what begins with them.
        if page.parts(corner[1]) && count > 0 {
            broken.broke.is_pushed = true;
            let more = lines[0].height.max(LayoutUnit::LEAST);
            broken.broke.lacks(page, ZERO, more);
            return ZERO;
        }
        let mut by = vec![ZERO; count];
        if count > 0
            && let Some(lead) = page.lead(corner[1], corner[1])
        {
            let over = page.at + corner[1] + lines[0].height - page.high(ZERO);
            broken.broke.lacks(page, ZERO, over);
            broken.broke.breaks(page, ZERO, true);
            by.fill(lead - corner[1]);
        }
        // As in Chrome 159 what is higher than a column is alone in it: how much of the line at a place stands out of its column then.
        let alone = |y: LayoutUnit, line: usize| {
            let less = lines[line].height - (page.next(y) - y);
            (lines[line].height > page.high(y)).then_some(less)
        };
        // The first line of the column, and the one that is looked at.
        let (mut first, mut at) = (0, 0);
        let mut more = by.last().copied().unwrap_or(ZERO);
        while at < count {
            let top = |line: usize, by: &[LayoutUnit]| corner[1] + lines[line].top + by[line];
            let y = top(at, &by);
            let height = match at + 1 == count {
                true => lines[at].height + below,
                false => lines[at].height,
            };
            // One that begins a column does so behind a break, but for the first.
            let begins = page.within(y).is_zero();
            if lines[at].height.is_zero()
                || at == first && begins && height <= page.high(y).max(lines[at].height)
                || !begins && page.holds(y, height)
            {
                at += 1;
                if let Some(less) = alone(y, at - 1) {
                    more -= less;
                    by[at..].fill(more);
                    first = at;
                }
                continue;
            }
            let own = lines[at].height;
            let is_line = at > first && begins || !page.holds(y, own);
            let ends = if is_line { own } else { height };
            let over = page.over(y, ends);
            let over = if over > ZERO { over } else { ends };
            // The column that has no room for it, which is the one before where the line begins one.
            let place = match at > first && begins {
                true => y - LayoutUnit::LEAST,
                false => y,
            };
            broken.broke.lacks(page, place, over);
            if at == first && begins {
                broken.broke.breaks(page, place, true);
                at += 1;
                continue;
            }
            // As in Chrome 159 the orphans are kept where both would ask for a line.
            let least = first + orphans as usize;
            let mut start = at.min(count.saturating_sub(widows as usize)).max(least);
            if start > at && !is_line && at > first {
                // An edge below has no room. As in Chrome 159 the break is no bad one then, and between two lines, but for one that
                // comes before the box and in the one that has the edge.
                let goes = page.holds(y, own + edge) && page.is_behind;
                start = if goes && first == 0 && !page.is_first {
                    0
                } else {
                    at
                };
            } else if start > at {
                // As a whole it goes on, or it breaks where it has to.
                let goes = first == 0 && !page.is_first && !(page.keeps && at > 0);
                start = if goes { 0 } else { at };
                broken.broke.breaks(page, place, start > 0);
            }
            // The first line of all has at most the edges of boxes above it.
            if start == 0 && !lines[0].top.is_zero() {
                // It is below a float, so that there is room for a break above it.
            } else if start == 0 && page.is_first {
                broken.broke.breaks(page, place, true);
                if begins {
                    at += 1;
                    continue;
                }
            } else if start == 0 {
                // It is laid out once more from there.
                broken.broke.is_pushed = true;
                return ZERO;
            }
            let y = top(start, &by);
            if !page.within(y).is_zero() {
                more = by[start] + page.next(y) - y;
                by[start..].fill(more);
            }
            (first, at) = (start, start + 1);
            let y = top(start, &by);
            if let Some(less) = alone(y, start) {
                broken.broke.lacks(page, y, less);
                broken.broke.breaks(page, y, true);
                more -= less;
                by[at..].fill(more);
                first = at;
            }
        }
        for (line, by) in lines.iter_mut().zip(&by) {
            line.top += *by;
            line.baseline += *by;
            line.pieces.iter_mut().for_each(|piece| piece.at[1] += *by);
        }
        broken.broke.deep += more;
        more
    }
}

impl Broken {
    pub fn new(page: Option<Page>) -> Broken {
        Broken {
            page,
            ..Broken::default()
        }
    }

    /// Where the child begins that is laid out for columns now.
    pub fn asked(&self) -> Option<LayoutUnit> {
        self.asked
    }

    /// Where a float goes that would have its upper border so far down, and the columns that it is laid out for first, if it is.
    /// `edge`: where the content of the box around it begins, `end`: where what is above the float ends, and its own margin.
    pub fn float(
        &mut self,
        node: &BoxNode,
        kid: &Fragment,
        mut top: LayoutUnit,
        [edge, end, margin]: [LayoutUnit; 3],
    ) -> (LayoutUnit, Option<Page>) {
        let (kind, height) = (kind(node), kid.size[1]);
        let tall = match kind {
            Kind::Free => kid.broke.tall,
            _ => height,
        };
        self.broke.tall = self.broke.tall.max(tall);
        let Some(page) = self.page else {
            return (top, None);
        };
        let is_empty = self.placed.is_empty();
        let is_first = page.is_first && is_empty;
        let begins = |top: LayoutUnit, is_pushed: bool| Page {
            is_first: is_pushed
                || match is_empty {
                    true => page.begins(top),
                    false => page.within(top).is_zero(),
                },
            below: ZERO,
            is_behind: false,
            keeps: false,
            ..page.from(top)
        };
        if let Some(asked) = self.asked.take() {
            // As in Chrome 159 one that has gone on to another column asks for no more room there.
            if is_first || !page.within(asked).is_zero() {
                self.broke.lack = self.broke.lack.min(kid.broke.lack);
            }
            if !kid.broke.is_pushed {
                self.broke.is_bad |= kid.broke.is_bad;
                return (asked, None);
            }
            let next = page.end(asked) + margin;
            self.asked = Some(next);
            return (next, Some(begins(next, true)));
        }
        let next = page.end(end);
        if self.placed.is_empty()
            && let Some(lead) = page.lead(top, edge)
        {
            let over = page.at + top + tall - page.high(ZERO);
            self.broke.lacks(page, ZERO, over.max(LayoutUnit::LEAST));
            self.broke.breaks(page, ZERO, true);
            top = lead;
        } else if !self.placed.is_empty() && top > next {
            // §4.2: a margin above that a break is in ends there, and its own is no part of that.
            top = next + margin;
        }
        if page.holds(top, height) {
            return (top, None);
        }
        if kind == Kind::Free {
            self.asked = Some(top);
            return (top, Some(begins(top, false)));
        }
        if !page.within(top).is_zero() {
            self.broke.lacks(page, top, page.over(top, height));
            top = page.next(top) + margin;
        }
        (top, None)
    }

    /// §3.1: where a break is to be avoided before a child, whose place is behind so far a content, it comes before the ones above that stay with it, if that is in this column.
    fn pulled(
        &self,
        page: Page,
        (number, end): (usize, LayoutUnit),
        join: Join,
        starts: &[usize],
    ) -> Option<usize> {
        let mut avoids = join == Join::Avoid;
        let mut found = (number, ZERO);
        for (above, top, own) in self.placed.iter().rev() {
            if !avoids {
                break;
            }
            found = (*above, *top);
            avoids = *own;
        }
        let (start, top) = found;
        // In a column before it nothing is won.
        let is_near = page.ends_in(top) == page.ends_in(end);
        let is_one = start != number && !avoids && is_near && !page.within(top).is_zero();
        (is_one && !starts.contains(&start) && start != self.placed[0].0).then_some(start)
    }
}
