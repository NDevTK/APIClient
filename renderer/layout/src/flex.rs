//! css-flexbox-1 §9 Flex Layout Algorithm. It is one function of what is known of the items: what it still needs of them it asks for at
//! once, their widths or a layout of each in a space, and begins again when they are there. So it keeps nothing meanwhile, and goes
//! through the items a few times however many there are.
//!
//! Residual. Not covered: `visibility: collapse`. The next diff builds: §9.4 step 10. Absence shows as: a folded part of a menu that keeps
//! its place.

use crate::floats::BesideId;
use crate::flow::{Frame, Layouter, Set, Space, State, bordered, edges, said_height, shifted};
use crate::form;
use crate::fragment::{Edge, FragmentId, Loose, Point, Stand, Way};
use crate::grid::GivenId;
use crate::store::{BoxId, Contents};
use crate::style::{
    Align, Aligned, BOTTOM, Basis, BoxStyle, Flex, LEFT, Overflow, Position, RIGHT, Sides, Size,
    TOP,
};
use crate::tree::Content;
use crate::unit::LayoutUnit;
use std::ops::Range;

/// The sides that an axis begins and ends with: 0 is across, 1 is down.
const STARTS: [usize; 2] = [LEFT, TOP];
const ENDS: [usize; 2] = [RIGHT, BOTTOM];

/// An item while its container is laid out.
struct Item<'a> {
    /// Its place among the children.
    at: usize,
    id: BoxId,
    style: &'a BoxStyle,
    /// None for one that is `auto`.
    margin: Sides<Option<LayoutUnit>>,
    /// Borders and paddings along each axis.
    edges: Point,
    align: Aligned,
    /// It is as large across the line as the line is.
    stretches: bool,
    /// The cross size that it has before its line has one.
    cross: Set,
    /// Along the line: "flex base size", its used least and greatest size, and its "target main size".
    base: LayoutUnit,
    least: LayoutUnit,
    most: LayoutUnit,
    size: LayoutUnit,
}

impl Item<'_> {
    fn margins(&self, axis: usize) -> LayoutUnit {
        let of = |side: usize| self.margin[side].unwrap_or_default();
        of(STARTS[axis]) + of(ENDS[axis])
    }

    /// "Hypothetical main size".
    fn first(&self) -> LayoutUnit {
        self.base.min(self.most).max(self.least)
    }

    /// Its size across the line within what its style allows.
    fn limited(&self, space: Space, axis: usize, size: LayoutUnit) -> LayoutUnit {
        let of = |size: &Size| {
            said(
                self.style,
                size,
                axis,
                space,
                &edges(self.style, space.whole()),
            )
        };
        let size = size.min(of(&self.style.most[axis]).unwrap_or(LayoutUnit::MAX));
        let least = of(&self.style.least[axis]).unwrap_or(LayoutUnit::ZERO);
        size.max(least).max(self.edges[axis])
    }
}

/// How large the border box is along an axis, where the style says a length for it that is known.
pub(crate) fn said(
    style: &BoxStyle,
    size: &Size,
    axis: usize,
    space: Space,
    edges: &Sides<LayoutUnit>,
) -> Option<LayoutUnit> {
    if axis == 1 {
        return said_height(style, size, space, edges);
    }
    let margin = |side: usize| {
        let margin = style.margin[side].as_ref();
        margin.map_or(LayoutUnit::ZERO, |margin| margin.get(space.width))
    };
    match size {
        Size::Of(length) => {
            let across = edges[LEFT] + edges[RIGHT];
            Some(bordered(style, length.get(space.width), across))
        }
        Size::Stretch => Some(space.width - margin(LEFT) - margin(RIGHT)),
        _ => None,
    }
}

/// css-align-3 §4 and §5, along an axis: how far the first of what is aligned stands from the start, and what is added between two.
#[derive(Clone, Copy, Default)]
pub(crate) struct Shifts {
    first: f64,
    between: f64,
}

impl Shifts {
    /// Where the one of this number goes beside the sizes of those before it, rounded as Chrome 159 does it.
    pub(crate) fn at(self, number: usize) -> LayoutUnit {
        LayoutUnit::of(self.first as f32) + LayoutUnit::nearest(self.between * number as f64)
    }
}

/// `is_reversed`: the axis begins at its end; and `is_left`: its start is at the left.
pub(crate) fn distributed(
    (align, is_safe): Aligned,
    free: LayoutUnit,
    count: usize,
    is_reversed: bool,
    is_left: bool,
) -> Shifts {
    let is_over = free < LayoutUnit::ZERO;
    let (free, count) = (free.pixels(), count as f64);
    let at = |first: f64, between: f64| Shifts { first, between };
    match align {
        _ if is_over && is_safe => Shifts::default(),
        Align::FlexEnd => at(free, 0.0),
        Align::Start if is_reversed => at(free, 0.0),
        Align::End if !is_reversed => at(free, 0.0),
        Align::Left if !is_left => at(free, 0.0),
        Align::Right if is_left => at(free, 0.0),
        Align::Center => at(free / 2.0, 0.0),
        Align::SpaceBetween if !is_over && count > 1.0 => at(0.0, free / (count - 1.0)),
        Align::SpaceAround if !is_over => at(free / count / 2.0, free / count),
        Align::SpaceEvenly if !is_over => at(free / (count + 1.0), free / (count + 1.0)),
        _ => Shifts::default(),
    }
}

/// The edge that something alone on an axis stands at, as `distributed` places it.
pub(crate) fn edge(align: Align, is_reversed: bool, is_left: bool) -> Edge {
    let free = LayoutUnit::whole(2);
    let shift = distributed((align, false), free, 1, is_reversed, is_left).first;
    match () {
        () if shift == 0.0 => Edge::Start,
        () if shift < 2.0 => Edge::Center,
        () => Edge::End,
    }
}

/// §9.3 step 5 "collect flex items into flex lines".
fn broken(
    items: &[Item<'_>],
    room: Option<LayoutUnit>,
    axis: usize,
    gap: LayoutUnit,
) -> Vec<Range<usize>> {
    let mut lines = Vec::new();
    let (mut start, mut used) = (0, LayoutUnit::ZERO);
    for (at, item) in items.iter().enumerate() {
        let size = item.first() + item.margins(axis);
        let with = used + size + if at > start { gap } else { LayoutUnit::ZERO };
        used = match room {
            Some(room) if at > start && with > room => {
                lines.push(start..at);
                start = at;
                size
            }
            _ => with,
        };
    }
    lines.push(start..items.len());
    lines
}

/// §9.7 Resolving Flexible Lengths, for items of one line in so much room without its gaps.
fn resolve(items: &mut [Item<'_>], axis: usize, room: LayoutUnit) {
    let sum = |items: &[Item<'_>], of: &dyn Fn(&Item<'_>) -> LayoutUnit| {
        let sizes = items.iter().map(|item| of(item) + item.margins(axis));
        sizes.fold(LayoutUnit::ZERO, |a, b| a + b)
    };
    let grows = sum(items, &|item| item.first()) < room;
    let factor = |item: &Item<'_>| {
        let of = if grows {
            item.style.item.grow
        } else {
            item.style.item.shrink
        };
        f64::from(of.get())
    };
    let mut is_frozen: Vec<bool> = Vec::with_capacity(items.len());
    for item in &mut *items {
        let first = item.first();
        let is_stiff = factor(item) == 0.0
            || if grows {
                item.base > first
            } else {
                item.base < first
            };
        item.size = if is_stiff { first } else { item.base };
        is_frozen.push(is_stiff);
    }
    // What is free where each item that is not frozen has its base size.
    let free = |items: &[Item<'_>], is_frozen: &[bool]| {
        let sizes = items.iter().zip(is_frozen).map(|(item, is_frozen)| {
            let size = if *is_frozen { item.size } else { item.base };
            size + item.margins(axis)
        });
        room - sizes.fold(LayoutUnit::ZERO, |a, b| a + b)
    };
    let initial = free(items, &is_frozen).pixels();
    while is_frozen.contains(&false) {
        let open = |is_frozen: &[bool], of: &dyn Fn(&Item<'_>) -> f64| -> f64 {
            let open = items
                .iter()
                .zip(is_frozen)
                .filter(|(_, is_frozen)| !**is_frozen);
            open.map(|(item, _)| of(item)).sum()
        };
        let factors = open(&is_frozen, &factor);
        let mut left = free(items, &is_frozen).pixels();
        if factors < 1.0 && (initial * factors).abs() < left.abs() {
            left = initial * factors;
        }
        let weight = |item: &Item<'_>| match grows {
            true => factor(item),
            false => factor(item) * (item.base - item.edges[axis]).pixels(),
        };
        let mut weights = open(&is_frozen, &weight);
        let mut total = LayoutUnit::ZERO;
        let mut changes = vec![LayoutUnit::ZERO; items.len()];
        // Each takes its share of what is left, to the nearest 1/64, the last one first, as Chrome 159 has them.
        for (at, item) in items.iter_mut().enumerate().rev() {
            if is_frozen[at] {
                continue;
            }
            let share = left * weight(item) / weights;
            let share = LayoutUnit::nearest(if share.is_finite() { share } else { 0.0 });
            weights -= weight(item);
            left -= share.pixels();
            let wanted = item.base + share;
            item.size = wanted.min(item.most).max(item.least);
            changes[at] = item.size - wanted;
            total += changes[at];
        }
        let zero = LayoutUnit::ZERO;
        for (is_frozen, change) in is_frozen.iter_mut().zip(changes) {
            *is_frozen |=
                total == zero || total > zero && change > zero || total < zero && change < zero;
        }
    }
}

/// What the lines of a container are laid out in, the same for all its items.
#[derive(Clone, Copy)]
struct Axes<'a> {
    flex: &'a Flex,
    main: usize,
    cross: usize,
    /// The content box, as far as it is known.
    inner: [Option<LayoutUnit>; 2],
    /// What an item is laid out in.
    space: Space,
}

impl Layouter {
    /// The fragment of a box in a space, or none and a frame that finds it.
    pub(crate) fn wanted(
        &self,
        waits: &mut Vec<Frame>,
        id: BoxId,
        space: Space,
    ) -> Option<FragmentId> {
        let known = self.known(id, space);
        if known.is_none() {
            waits.push(Frame::layout(id, space));
        }
        known
    }

    /// Puts the items of a container into its `state`: how far down from its upper edge they make it go where nothing says its height,
    /// or the frames that are to run before this is asked again.
    pub(crate) fn flex(
        &mut self,
        contents: &Contents,
        state: &mut State,
        space: Space,
        kids: &[BoxId],
        is_rtl: bool,
    ) -> Result<LayoutUnit, Vec<Frame>> {
        let own = state.style.clone();
        let flex = own
            .flex
            .as_ref()
            .expect("a flex container says how it lays out");
        let main = usize::from(flex.is_column);
        let inner = [Some(state.inner.width), state.inner.height];
        let axes = Axes {
            flex,
            main,
            cross: 1 - main,
            inner,
            space: Space {
                is_item: true,
                ..state.inner
            },
        };
        let cross = axes.cross;
        let gaps = [0, 1].map(|axis: usize| flex.gaps[axis].get(inner[axis].unwrap_or_default()));
        let mut waits = Vec::new();
        let mut items = Vec::new();
        let mut aside = Vec::new();
        for (at, id) in kids.iter().enumerate() {
            let style = &contents.get(*id).style;
            if style.is_out_of_flow() {
                aside.push((at, *id, style));
                continue;
            }
            items.extend(self.item(contents, &mut waits, axes, at, *id));
        }
        if !waits.is_empty() {
            return Err(waits);
        }
        items.sort_by_key(|item| item.style.item.order);

        // Those of the container's own box, along each axis.
        let around = [0, 1].map(|axis: usize| {
            // Along the first the bar may be among the edges.
            match axis {
                0 => state.width - state.inner.width,
                _ => state.edges[TOP] + state.edges[BOTTOM] + state.bars[1],
            }
        });
        let room = inner[main].or_else(|| {
            let most = said(&own, &own.most[main], main, space, &state.edges)?;
            Some((most - around[main]).or_zero())
        });
        let lines = broken(&items, room.filter(|_| flex.wraps), main, gaps[main]);
        let used = |line: &[Item<'_>], of: &dyn Fn(&Item<'_>) -> LayoutUnit| {
            let sizes = line.iter().map(|item| of(item) + item.margins(main));
            let gap = gaps[main].times((line.len() as f32 - 1.0).max(0.0));
            sizes.fold(gap, |a, b| a + b)
        };
        let whole = inner[main].unwrap_or_else(|| {
            let lines = lines
                .iter()
                .map(|line| used(&items[line.clone()], &|item| item.first()));
            let content = lines.max().unwrap_or_default();
            state.outer_height(space, content + around[main]) - around[main]
        });
        let mut spaces = Vec::new();
        for line in &lines {
            let items = &mut items[line.clone()];
            let gap = gaps[main].times((items.len() as f32 - 1.0).max(0.0));
            resolve(items, main, whole - gap);
            spaces.extend(items.iter().map(|item| {
                let mut sets = [item.cross; 2];
                // §9.8: percentages of a size that the content decides are of none.
                sets[main] = match inner[main] {
                    Some(_) => Set::To(item.size),
                    None => Set::Loose(item.size),
                };
                Space {
                    sets,
                    fits: item.cross == Set::Own && main == 1,
                    ..axes.space
                }
            }));
        }
        let mut found = Vec::new();
        for (item, space) in items.iter().zip(&spaces) {
            found.extend(self.wanted(&mut waits, item.id, *space));
        }
        if !waits.is_empty() {
            return Err(waits);
        }

        // §9.4 step 8, "calculate the cross size of each flex line".
        // For an item that is aligned by its first or its last baseline which of them, and how much of it is above and below that.
        let baseline = |item: &Item<'_>, id: FragmentId| {
            let fragment = self.get(id);
            let which = match item.align.0 {
                Align::Baseline => 0,
                Align::LastBaseline => 1,
                _ => return None,
            };
            let above = item.margin[TOP].filter(|_| main == 0 && item.margin[BOTTOM].is_some())?;
            let above = above + fragment.baselines[which].unwrap_or(fragment.size[1]);
            let below = fragment.size[1] + item.margins(1) - above;
            Some((which, [above, below]))
        };
        // The size of each line, and how much is above the first baseline that it shares and below the last one.
        let mut sizes: Vec<(LayoutUnit, [LayoutUnit; 2])> = Vec::new();
        for line in &lines {
            let (mut most, mut groups) = (LayoutUnit::ZERO, [[LayoutUnit::NONE; 2]; 2]);
            for (item, id) in items[line.clone()].iter().zip(&found[line.clone()]) {
                match baseline(item, *id) {
                    Some((which, of)) => {
                        let group = &mut groups[which];
                        *group = [group[0].max(of[0]), group[1].max(of[1])];
                    }
                    None => most = most.max(self.get(*id).size[cross] + item.margins(cross)),
                }
            }
            let most = groups.iter().fold(most, |most, of| most.max(of[0] + of[1]));
            sizes.push((most, [groups[0][0], groups[1][1]]));
        }
        let between = gaps[cross].times(lines.len() as f32 - 1.0);
        let content = sizes.iter().fold(between, |sum, size| sum + size.0);
        let over = inner[cross]
            .unwrap_or_else(|| state.outer_height(space, content + around[cross]) - around[cross]);
        let count = lines.len();
        let mut free = over - content;
        if !flex.wraps {
            sizes[0].0 = over;
        } else if matches!(flex.lines.0, Align::Normal | Align::Stretch) && free > LayoutUnit::ZERO
        {
            // Step 9, "handle 'align-content: stretch'".
            for (size, left) in sizes.iter_mut().zip((1..=count).rev()) {
                let share = LayoutUnit::nearest(free.pixels() / left as f64);
                size.0 += share;
                free -= share;
            }
        }

        // Step 11, "determine the used cross size of each flex item".
        for (line, size) in lines.iter().zip(&sizes) {
            for at in line.clone() {
                let item = &items[at];
                let room = size.0 - item.margins(cross);
                // One that is as wide as its content is so in its line, and not in the container, where there are several lines.
                let is_auto = matches!(item.style.size[cross], Size::Auto | Size::FitContent);
                let is_shrunk = flex.wraps && cross == 0 && is_auto && item.style.ratio.is_none();
                let is_box = !matches!(contents.get(item.id).content, Content::Replaced(..));
                let size = if item.cross != Set::Own {
                    continue;
                } else if item.stretches {
                    room
                } else if is_shrunk && is_box {
                    let Some(widths) = self.wanted_widths(&mut waits, item.id) else {
                        continue;
                    };
                    let [least, most] = widths.map(|width| width + item.edges[cross]);
                    most.min(room).max(least)
                } else {
                    continue;
                };
                let size = item.limited(axes.space, cross, size);
                let fragment = self.get(found[at]);
                if fragment.size[cross] == size && !fragment.is_asked {
                    continue;
                }
                spaces[at].sets[cross] = Set::To(size);
                spaces[at].fits = false;
                if let Some(id) = self.wanted(&mut waits, item.id, spaces[at]) {
                    found[at] = id;
                }
            }
        }
        if !waits.is_empty() {
            return Err(waits);
        }

        // §9.5 and §9.6: from the start of each axis, and then turned where that is its right or its lower end.
        let is_turned = {
            let is_across_turned =
                |is_reversed: bool, axis: usize| is_reversed != (axis == 0 && is_rtl);
            let mut turned = [false; 2];
            turned[main] = is_across_turned(flex.is_reversed, main);
            turned[cross] = is_across_turned(flex.is_wrap_reversed, cross);
            turned
        };
        let sides = |axis: usize| match is_turned[axis] {
            true => [ENDS[axis], STARTS[axis]],
            false => [STARTS[axis], ENDS[axis]],
        };
        let extent = {
            let mut extent = [over; 2];
            extent[main] = whole;
            extent
        };
        let mut places = vec![([LayoutUnit::ZERO; 2], None); kids.len()];
        let shifts = match flex.wraps {
            true => distributed(flex.lines, free, count, flex.is_wrap_reversed, true),
            false => Shifts::default(),
        };
        let mut down = LayoutUnit::ZERO;
        for (number, (line, (size, groups))) in lines.iter().zip(&sizes).enumerate() {
            let line_at = down + shifts.at(number);
            let items = &items[line.clone()];
            let free = whole - used(items, &|item| item.size);
            let autos = |item: &Item<'_>, axis: usize| {
                sides(axis)
                    .iter()
                    .filter(|side| item.margin[**side].is_none())
                    .count() as i32
            };
            let all: i32 = items.iter().map(|item| autos(item, main)).sum();
            let auto = match all > 0 && free > LayoutUnit::ZERO {
                true => free.over(all),
                false => LayoutUnit::ZERO,
            };
            let is_left = main == 1 || !is_turned[0];
            let count = items.len();
            let shifts = match all > 0 && free > LayoutUnit::ZERO {
                true => Shifts::default(),
                false => distributed(flex.justify, free, count, flex.is_reversed, is_left),
            };
            let mut along = LayoutUnit::ZERO;
            for (number, (item, id)) in items.iter().zip(&found[line.clone()]).enumerate() {
                let fragment = self.get(*id);
                let [start, end] = sides(main).map(|side| item.margin[side].unwrap_or(auto));
                let mut at = [LayoutUnit::ZERO; 2];
                at[main] = along + shifts.at(number) + start;
                along += start + item.size + end + gaps[main];

                let own = fragment.size[cross];
                let free = *size - own - item.margins(cross);
                let shift = match autos(item, cross) {
                    0 => match baseline(item, *id) {
                        Some((0, [above, _])) => groups[0] - above,
                        Some((_, [_, below])) => free - (groups[1] - below),
                        None => {
                            let is_left = cross == 1 || !is_turned[0];
                            distributed(item.align, free, 1, flex.is_wrap_reversed, is_left).at(0)
                        }
                    },
                    count if free > LayoutUnit::ZERO && item.margin[sides(cross)[0]].is_none() => {
                        free.over(count)
                    }
                    _ => LayoutUnit::ZERO,
                };
                at[cross] = line_at + shift + item.margin[sides(cross)[0]].unwrap_or_default();
                for axis in 0..2 {
                    if is_turned[axis] {
                        at[axis] = extent[axis] - at[axis] - fragment.size[axis];
                    }
                    at[axis] += state.edges[STARTS[axis]];
                }
                // The end that scrolls comes behind the margins.
                let [left, right] = [LEFT, RIGHT].map(|side| item.margin[side].unwrap_or_default());
                state.goes([at[0] - left, at[0] + fragment.size[0] + right]);
                let start = at[1] - item.margin[TOP].unwrap_or_default();
                state.start = Some(state.start.map_or(start, |old| old.min(start)));
                let end = at[1] + fragment.size[1] + item.margin[BOTTOM].unwrap_or_default();
                state.end = Some(state.end.map_or(end, |old| old.max(end)));
                let at = shifted(item.style, at, state.inner);
                state.reaches(at, fragment.extent());
                places[item.at] = (at, Some(*id));
            }
            down += *size + gaps[cross];
        }
        // §4.1 Absolutely-Positioned Flex Children: each as if it were the only item, as large as it is.
        for (at, id, style) in aside {
            let corner = STARTS.map(|side| state.edges[side]);
            let align = style.item.align.unwrap_or(flex.items).0;
            let align = align.of_item(cross, contents.get(id).text.is_rtl);
            let mut ends = [Edge::Start; 2];
            let is_left = main == 1 || !is_turned[0];
            ends[main] = edge(flex.justify.0, flex.is_reversed, is_left);
            ends[cross] = edge(align, flex.is_wrap_reversed, cross == 1 || !is_turned[0]);
            for axis in 0..2 {
                if is_turned[axis] {
                    ends[axis] = match ends[axis] {
                        Edge::Start => Edge::End,
                        Edge::Center => Edge::Center,
                        Edge::End => Edge::Start,
                    };
                }
            }
            places[at].0 = corner;
            state.loose.push(Loose {
                way: Way::default().behind(at as u32),
                id,
                is_fixed: style.position == Position::Fixed,
                is_top: style.is_top,
                stand: Stand {
                    at: corner,
                    size: extent,
                    ends,
                },
            });
        }
        for (at, place) in places.iter().enumerate() {
            let (by, Some(id)) = place else {
                continue;
            };
            let fragment = self.get(*id);
            let loose = fragment.loose.iter();
            state
                .loose
                .extend(loose.map(|loose| loose.within(at as u32, *by)));
        }
        state.kids = places;
        state.baselines = self.baselines(state, &items, &lines);
        let content = if main == 1 { whole } else { over };
        Ok(state.edges[TOP] + content)
    }

    /// §9.9 Intrinsic Sizes, across: how wide the content of a container is with each line cut where it may be and with none. An error
    /// has the frames that find what it needs first.
    pub(crate) fn flex_widths(
        &self,
        contents: &Contents,
        id: BoxId,
        kids: &[BoxId],
    ) -> Result<Point, Vec<Frame>> {
        let node = contents.get(id);
        let flex = node.style.flex.as_ref().expect("a flex container");
        let zero = LayoutUnit::ZERO;
        let (mut waits, mut all) = (Vec::new(), Vec::new());
        for kid in kids {
            let style = &contents.get(*kid).style;
            if style.is_out_of_flow() {
                continue;
            }
            let Some(widths) = self.contribution(&mut waits, contents, *kid) else {
                continue;
            };
            // §9.9.3: one that does not grow is no larger than its base size, and one that does not shrink no smaller.
            let base = match &style.item.basis {
                Basis::Of(Size::Of(length)) if !flex.is_column && !length.asks() => {
                    let sides = edges(style, [zero; 2]);
                    let own = bordered(style, length.get(zero), sides[LEFT] + sides[RIGHT]);
                    let margin = |side: usize| {
                        let margin = style.margin[side].as_ref();
                        margin.map_or(zero, |margin| margin.get(zero))
                    };
                    Some(own + margin(LEFT) + margin(RIGHT))
                }
                _ => None,
            };
            all.push(widths.map(|width| match base {
                Some(base) => {
                    let most = if style.item.grow.get() == 0.0 {
                        base
                    } else {
                        LayoutUnit::MAX
                    };
                    let least = if style.item.shrink.get() == 0.0 {
                        base
                    } else {
                        zero
                    };
                    width.min(most).max(least)
                }
                None => width,
            }));
        }
        if !waits.is_empty() {
            return Err(waits);
        }
        let gaps = flex.gaps[0]
            .get(zero)
            .times((all.len() as f32 - 1.0).max(0.0));
        let mut found = [0, 1].map(|which: usize| {
            let widths = all.iter().map(|widths| widths[which]);
            match flex.is_column || which == 0 && flex.wraps {
                true => widths.max().unwrap_or_default(),
                false => widths.fold(gaps, |a, b| a + b),
            }
        });
        // §9.9.2: columns stand beside each other, as many as a layout in the widest item's width makes.
        if flex.is_column && flex.wraps {
            let sides = edges(&node.style, [zero; 2]);
            let width = found[1] + sides[LEFT] + sides[RIGHT];
            let space = Space {
                width,
                height: None,
                fits: false,
                is_first: false,
                is_quirky: false,
                is_rtl: node.text.is_rtl,
                beside: BesideId::NONE,
                taken: LayoutUnit::ZERO,
                above: LayoutUnit::ZERO,
                more: [LayoutUnit::ZERO; 2],
                page: None,
                clamp: None,
                given: [GivenId::default(); 2],
                is_item: true,
                justify: None,
                sets: [Set::To(width), Set::Own],
            };
            let Some(laid) = self.wanted(&mut waits, id, space) else {
                return Err(waits);
            };
            found[1] = found[1].max(self.get(laid).ends[0] - sides[LEFT]);
        }
        Ok(found)
    }

    /// §8.5 Flex Container Baselines. As in Chrome 159 the lines and the items of each come as they are seen, whatever is reversed, and
    /// the first of them counts even if its baseline is made of its edge.
    fn baselines(
        &self,
        state: &State,
        items: &[Item<'_>],
        lines: &[Range<usize>],
    ) -> [Option<LayoutUnit>; 2] {
        let flex = state.style.flex.as_ref().expect("it is a flex container");
        let of = |which: usize| {
            let line = match (which == 0) != flex.is_wrap_reversed {
                true => lines.first(),
                false => lines.last(),
            };
            let line = &items[line?.clone()];
            let shares = |item: &Item<'_>, which: usize| {
                let align = [Align::Baseline, Align::LastBaseline][which];
                !flex.is_column && item.align.0 == align
            };
            let shared = [which, 1 - which].into_iter().find_map(|which| {
                let item = line.iter().find(|item| shares(item, which))?;
                Some((item, which))
            });
            let end = match (which == 0) != flex.is_reversed {
                true => line.first(),
                false => line.last(),
            };
            let (item, which) = shared.or(end.map(|end| (end, which)))?;
            let (at, id) = &state.kids[item.at];
            let fragment = self.get(id.expect("an item is in the flow"));
            Some(at[1] + fragment.baselines[which].unwrap_or(fragment.size[1]))
        };
        [of(0), of(1)]
    }

    /// §9.2 step 3 "determine the flex base size and hypothetical main size", and §4.5 Automatic Minimum Size of Flex Items. None where
    /// something is found first.
    fn item<'a>(
        &self,
        contents: &'a Contents,
        waits: &mut Vec<Frame>,
        axes: Axes<'_>,
        at: usize,
        id: BoxId,
    ) -> Option<Item<'a>> {
        let Axes {
            flex,
            main,
            cross,
            inner,
            space,
        } = axes;
        let node = contents.get(id);
        let style: &BoxStyle = &node.style;
        let sides = edges(style, space.whole());
        let own = [0, 1].map(|axis: usize| sides[STARTS[axis]] + sides[ENDS[axis]]);
        let margin = [TOP, RIGHT, BOTTOM, LEFT].map(|side| {
            let margin = style.margin[side].as_ref();
            margin.map(|margin| margin.get(space.width))
        });
        let align = match style.item.align.unwrap_or(flex.items) {
            (Align::Normal, _) => (Align::Stretch, false),
            (align, is_safe) => (align.of_item(cross, node.text.is_rtl), is_safe),
        };
        let is_auto = [STARTS[cross], ENDS[cross]]
            .iter()
            .any(|side| margin[*side].is_none());
        let mut item = Item {
            at,
            id,
            style,
            margin,
            edges: own,
            align,
            stretches: align.0 == Align::Stretch && style.size[cross] == Size::Auto && !is_auto,
            cross: Set::Own,
            base: LayoutUnit::ZERO,
            least: LayoutUnit::ZERO,
            most: LayoutUnit::MAX,
            size: LayoutUnit::ZERO,
        };
        // §9.8: that of an item of one line is known before the line is.
        if let Some(over) = inner[cross].filter(|_| item.stretches && !flex.wraps) {
            let size = over - item.margins(cross);
            item.cross = Set::To(item.limited(space, cross, size));
        }
        let mut sets = [item.cross; 2];
        sets[main] = Set::Content;
        let by_content = Space {
            sets,
            fits: item.cross == Set::Own && main == 1,
            ..space
        };
        let is_replaced = matches!(node.content, Content::Replaced(..));
        // The least and the greatest size that its content gives it.
        let content = match main == 0 && !is_replaced {
            true => {
                let bar = style
                    .scrolls()
                    .then_some(style.bars.wide[0])
                    .filter(|_| style.overflow[1] == Overflow::Scroll);
                let around = own[0] + bar.unwrap_or_default();
                self.wanted_widths(waits, id)
                    .map(|widths| widths.map(|width| width + around))
            }
            false => {
                let found = self.wanted(waits, id, by_content);
                found.map(|id| [self.get(id).size[main]; 2])
            }
        }?;
        let said = |size: &Size| said(style, size, main, space, &sides);
        let fitting = inner[main].map_or(content[1], |room| {
            content[1].min(content[0].max(room - item.margins(main)))
        });
        let of = |size: &Size| match size {
            Size::MinContent => Some(content[0]),
            Size::MaxContent => Some(content[1]),
            Size::FitContent => Some(fitting),
            size => said(size),
        };
        let basis = match &style.item.basis {
            Basis::Of(Size::Auto) => of(&style.size[main]),
            Basis::Of(size) => of(size),
            Basis::Content => None,
        };
        let by_ratio = || {
            let over = match item.cross {
                Set::To(size) => Some(size),
                _ => self::said(style, &style.size[cross], cross, space, &sides),
            }?;
            form::by_ratio(style, &sides, main, over).filter(|_| !is_replaced)
        };
        item.base = basis.or_else(by_ratio).unwrap_or(content[1]);
        item.most = of(&style.most[main]).unwrap_or(LayoutUnit::MAX);
        let least = match &style.least[main] {
            Size::Auto if !matches!(style.overflow[main], Overflow::Visible | Overflow::Clip) => {
                None
            }
            Size::Auto => {
                let own = said(&style.size[main]).unwrap_or(LayoutUnit::MAX);
                Some(content[0].min(own).min(item.most))
            }
            size => of(size),
        };
        item.least = least.unwrap_or_default().max(own[main]);
        Some(item)
    }
}
