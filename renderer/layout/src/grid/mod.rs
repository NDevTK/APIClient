//! css-grid-2 §12 Grid Layout Algorithm. Like that of `flex` it is one function of what is known of the items: what it still needs of
//! them it asks for at once and begins again when that is there.
//!
//! Residual. Not covered: widths that change with the heights of the rows (§12.1 step 3); and a greatest width that is a share, for how
//! often tracks repeat where the grid is as wide as its content. The next diffs build: the second pass over the columns; and widths of a
//! content by what is around it. Absence shows as: a picture that is too wide for its row, and one column where several fit.

mod placement;
pub mod style;
mod sub;
mod tracks;

pub use sub::{Given, GivenId};

use crate::flex::{distributed, edge, said};
use crate::flow::{Frame, Layouter, Set, Space, State, bordered, edges, shifted};
use crate::fragment::{Edge, FragmentId, Loose, Point, Stand, Way};
use crate::place::Area;
use crate::store::{BoxId, Contents};
use crate::style::{Align, Aligned, BOTTOM, BoxStyle, LEFT, Overflow, Position, RIGHT, Size, TOP};
use crate::tree::Content;
use crate::unit::LayoutUnit;
use placement::{Around, Axis, Between, Placed, place};
use renderer_base::hash::Seeded;
use std::collections::HashMap;
use std::sync::Arc;
use style::{Breadth, Grid, Lines, Times, Track};
use sub::{Along, Joined};
use tracks::{Room, Tracks, Want};

/// The sides that an axis begins and ends with: 0 is across, 1 is down.
const STARTS: [usize; 2] = [LEFT, TOP];
const ENDS: [usize; 2] = [RIGHT, BOTTOM];

const ZERO: LayoutUnit = LayoutUnit::ZERO;

/// The tracks of a grid that is laid out, for who asks for them and for the boxes that stand by its lines.
#[derive(Debug)]
pub struct Drawn {
    /// How many times what is repeated to fill the grid stands there, across and down.
    fills: [u32; 2],
    axes: [Along; 2],
    /// Of a subgrid.
    given: [Option<Arc<Given>>; 2],
    /// §4 "grid area": the containing block of each child that is an item, from the corner of the container's border box.
    pub areas: Vec<Area>,
}

/// Tracks beside each other: their first line and the one behind them, and from where to where they go in the content box.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Row {
    pub lines: Between,
    from: LayoutUnit,
    to: LayoutUnit,
    /// The size of the first, of the second and so on, by turns. None of tracks that are collapsed.
    pub sizes: Vec<LayoutUnit>,
    gap: LayoutUnit,
}

impl Drawn {
    /// §7.2.6.1 Resolved Value of a Standalone Track Listing: for each track the names of the line before it, and its size. The last has
    /// none, but the names of the line behind them all. §7.2.6.2 Resolved Value of a Subgridded Track Listing has the names alone, those that
    /// its own style gives.
    pub fn listed(&self, grid: &Grid, axis: usize) -> Vec<(Vec<style::Name>, Option<LayoutUnit>)> {
        if grid.subgrid[axis].is_some() {
            let Some(given) = &self.given[axis] else {
                return Vec::new();
            };
            let mut names = Axis::within(grid, axis, given.count, Around::default()).names();
            names.resize(given.count as usize + 1, Vec::new());
            return names.into_iter().map(|names| (names, None)).collect();
        }
        let names = Axis::new(grid, axis, self.fills[axis]).names();
        let of = |line: i32| {
            let own = usize::try_from(line).ok().and_then(|line| names.get(line));
            own.cloned().unwrap_or_default()
        };
        let mut listed = Vec::new();
        for row in &self.axes[axis].rows {
            for line in row.lines[0]..row.lines[1] {
                let at = (line - row.lines[0]) as usize;
                let size = match row.sizes.len() {
                    0 => ZERO,
                    count => row.sizes[at % count],
                };
                listed.push((of(line), Some(size)));
            }
        }
        if let Some(row) = self.axes[axis].rows.last() {
            listed.push((of(row.lines[1]), None));
        }
        listed
    }
}

impl Row {
    /// Where the track before a line ends, or the one behind it begins.
    fn edge(&self, line: i32, is_end: bool) -> LayoutUnit {
        let count = (line - self.lines[0]) as u32;
        if self.sizes.is_empty() || count == 0 {
            return self.from;
        }
        if line == self.lines[1] {
            return self.to;
        }
        let all = self.sizes.len() as u32;
        let round: LayoutUnit = self.sizes.iter().copied().sum();
        let rest = &self.sizes[..(count % all) as usize];
        let rest: LayoutUnit = rest.iter().copied().sum();
        let gaps = self.gap.of_many(count - u32::from(is_end));
        self.from + round.of_many(count / all) + rest + gaps
    }
}

/// An item while its container is laid out.
#[derive(Clone)]
struct Item<'a> {
    /// Its place among the children.
    at: usize,
    id: BoxId,
    style: &'a BoxStyle,
    is_replaced: bool,
    lines: [Between; 2],
    align: [Aligned; 2],
    /// Along which axes it is a subgrid.
    parts: [bool; 2],
}

impl Item<'_> {
    fn margin(&self, side: usize, whole: LayoutUnit) -> Option<LayoutUnit> {
        let margin = self.style.margin[side].as_ref();
        margin.map(|margin| margin.get(whole))
    }

    fn margins(&self, axis: usize, whole: LayoutUnit) -> LayoutUnit {
        let of = |side: usize| self.margin(side, whole).unwrap_or_default();
        of(STARTS[axis]) + of(ENDS[axis])
    }

    /// How many of its margins along an axis are `auto`.
    fn autos(&self, axis: usize) -> i32 {
        let sides = [STARTS[axis], ENDS[axis]].into_iter();
        sides
            .filter(|side| self.style.margin[*side].is_none())
            .count() as i32
    }

    /// How many tracks it goes over.
    fn count(&self, axis: usize) -> u32 {
        (self.lines[axis][1] - self.lines[axis][0]) as u32
    }

    /// §6.2 Grid Item Sizing: whether it goes by the size of its area, and there whether its style asks for that.
    fn stretches(&self, axis: usize) -> Option<bool> {
        // §9: "The subgrid is always stretched in its subgridded dimension(s)".
        if self.parts[axis] {
            return Some(true);
        }
        let is_open = self.style.size[axis] == Size::Auto && self.autos(axis) == 0;
        match self.align[axis].0 {
            Align::Stretch if is_open => Some(true),
            Align::Normal if is_open && !self.is_replaced => Some(false),
            _ => None,
        }
    }

    /// Whether it is as high as its area. One with a ratio is as high as that says, unless it is asked for or its width goes by it.
    fn fills_down(&self) -> bool {
        let has_ratio = self.is_replaced || self.style.ratio.is_some();
        let is_narrow = self.stretches(0).is_none() && self.style.size[0] == Size::Auto;
        self.stretches(1)
            .is_some_and(|is_asked| is_asked || !has_ratio || is_narrow)
    }

    /// The size of its border box where it fills an area along an axis, within what its style allows.
    fn filled(&self, axis: usize, space: Space, area: LayoutUnit) -> LayoutUnit {
        let own = edges(self.style, space.whole());
        let of = |size: &Size| said(self.style, size, axis, space, &own);
        let size = area - self.margins(axis, space.width);
        if self.parts[axis] {
            return size.or_zero();
        }
        let size = size.min(of(&self.style.most[axis]).unwrap_or(LayoutUnit::MAX));
        let least = of(&self.style.least[axis]).unwrap_or(ZERO);
        size.max(least).max(own[STARTS[axis]] + own[ENDS[axis]])
    }

    /// What it is laid out in, where its area is so wide, and so high if that is known.
    fn space(&self, around: Space, width: LayoutUnit, height: Option<LayoutUnit>) -> Space {
        // With a ratio and a known height that is asked for, it is as wide as that says.
        let is_told =
            self.style.ratio.is_some() && height.is_some() && self.stretches(1) == Some(true);
        let stretches = self.stretches(0).filter(|is_asked| *is_asked || !is_told);
        let own = Space {
            width,
            height,
            fits: stretches.is_none(),
            is_item: true,
            sets: [Set::Own; 2],
            given: [GivenId::default(); 2],
            ..around
        };
        let fills = [stretches == Some(true), self.fills_down()];
        let to = |axis: usize, area: Option<LayoutUnit>| match area.filter(|_| fills[axis]) {
            Some(area) => Set::To(self.filled(axis, own, area)),
            None => Set::Own,
        };
        Space {
            sets: [to(0, Some(width)), to(1, height)],
            ..own
        }
    }

    /// §12.5 "minimum contribution", where its sizes by its content are known; `whole` is what its percentages are of. `further`: what it asks for
    /// beside its margins, which is in `content` too.
    fn least(
        &self,
        (axis, further): (usize, LayoutUnit),
        whole: LayoutUnit,
        content: [LayoutUnit; 2],
        tracks: &Tracks,
    ) -> LayoutUnit {
        let is_open = match &self.style.size[axis] {
            Size::Auto | Size::Stretch => true,
            Size::Of(length) => length.asks(),
            _ => false,
        };
        if !is_open {
            return content[0];
        }
        let sides = edges(self.style, [whole; 2]);
        let sides = sides[STARTS[axis]] + sides[ENDS[axis]];
        let margins = self.margins(axis, whole) + further;
        let own = match &self.style.least[axis] {
            // §6.6 Automatic Minimum Size of Grid Items.
            Size::Auto => {
                let sets = &tracks.sets[tracks.between(self.lines[axis])];
                let overflow = self.style.overflow[axis];
                let is_asked = matches!(overflow, Overflow::Visible | Overflow::Clip)
                    && sets.iter().any(|set| set.is_least_auto())
                    && (self.count(axis) == 1 || !sets.iter().any(|set| set.is_flexible()));
                match is_asked {
                    true => {
                        let gaps = tracks.gap.of_many(self.count(axis) - 1);
                        let mut most = sets.iter().map(|set| set.fixed_most());
                        let most = most.try_fold(gaps, |sum, most| Some(sum + most?));
                        content[0].min(most.unwrap_or(LayoutUnit::MAX))
                    }
                    false => ZERO,
                }
            }
            Size::MinContent => content[0],
            Size::MaxContent => content[1],
            Size::Of(length) if !length.asks() => {
                bordered(self.style, length.get(ZERO), sides) + margins
            }
            _ => ZERO,
        };
        own.max(sides + margins)
    }
}

/// §7.2.3.2 Repeat-to-fill: how often the tracks of an automatic repetition stand there. The room is one that they stay within, or,
/// where it says so, one that they are to fill.
fn repeated(grid: &Grid, axis: usize, room: Option<(LayoutUnit, bool)>) -> u32 {
    let mut runs = grid.template[axis].iter();
    let own = runs.find(|run| !matches!(run.times, Times::Of(_)));
    let (Some(own), Some((room, is_least))) = (own, room) else {
        return 1;
    };
    let gap = grid.gaps[axis].get(room).or_zero();
    // Each is as large as its greatest size, or its least where that says no length.
    let size = |track: &Track| {
        let of = |breadth: &Breadth| match breadth {
            Breadth::Of(length) => Some(length.get(room).or_zero()),
            _ => None,
        };
        let least = of(&track.least);
        of(&track.most)
            .map(|most| most.max(least.unwrap_or_default()))
            .or(least)
    };
    let sum = |tracks: &[Track]| {
        let mut tracks = tracks.iter();
        tracks.try_fold(ZERO, |sum, track| Some(sum + size(track)? + gap))
    };
    let others = grid.template[axis].iter().map(|run| match run.times {
        Times::Of(times) => sum(&run.tracks).unwrap_or_default().of_many(times),
        _ => ZERO,
    });
    let others: LayoutUnit = others.sum();
    let Some(each) = sum(&own.tracks) else {
        return 1;
    };
    // As in Chrome 159 a repetition takes a pixel at least.
    let each = each.max(LayoutUnit::whole(1)).pixels();
    let count = (room + gap - others).pixels() / each;
    let count = if is_least {
        count.ceil()
    } else {
        count.floor()
    };
    count.clamp(1.0, f64::from(style::MOST)) as u32
}

/// The rows of tracks with what `justify-content` or `align-content` puts between them, in so much room.
fn drawn(tracks: &Tracks, align: Aligned, all: LayoutUnit, is_left: bool) -> Along {
    let free = all - tracks.sum();
    let count = tracks.count as i32;
    let is_over = free < ZERO;
    let (first, between) = match align.0 {
        Align::Normal | Align::Stretch | Align::Baseline | Align::LastBaseline => (ZERO, ZERO),
        Align::SpaceBetween | Align::SpaceAround | Align::SpaceEvenly if is_over || count == 0 => {
            (ZERO, ZERO)
        }
        Align::SpaceBetween if count == 1 => (ZERO, ZERO),
        Align::SpaceBetween => (ZERO, free.over(count - 1)),
        Align::SpaceAround => (free.over(count * 2), free.over(count)),
        Align::SpaceEvenly => (free.over(count + 1), free.over(count + 1)),
        _ => (distributed(align, free, 1, false, is_left).at(0), ZERO),
    };
    let gap = tracks.gap + between;
    let mut from = first;
    let mut last = first;
    let row = |stretch: &tracks::Stretch| {
        let sets = &tracks.sets[stretch.sets.clone()];
        let count = match stretch.is_collapsed {
            true => 0,
            false => (stretch.lines[1] - stretch.lines[0]) as u32,
        };
        let all: LayoutUnit = sets.iter().map(|set| set.base).sum();
        let sizes = sets.iter().map(|set| set.base.over(set.count as i32));
        // Those that are collapsed stand where the ones before them end.
        let from_here = if count > 0 { from } else { last };
        let row = Row {
            lines: stretch.lines,
            from: from_here,
            to: from_here + all + gap.of_many(count.saturating_sub(1)),
            sizes: sizes.collect(),
            gap,
        };
        if count > 0 {
            last = row.to;
            from = last + gap;
        }
        row
    };
    Along::new(tracks.stretches.iter().map(row).collect())
}

/// How an item is aligned across and down.
fn aligned(grid: &Grid, style: &BoxStyle, is_rtl: bool) -> [Aligned; 2] {
    let own = [
        style.item.justify.unwrap_or(grid.items[0]),
        style.item.align.unwrap_or(grid.items[1]),
    ];
    [0, 1].map(|axis: usize| (own[axis].0.of_item(axis, is_rtl), own[axis].1))
}

/// Which baseline an item is aligned by along an axis.
fn baseline_of(item: &Item<'_>, axis: usize) -> Option<usize> {
    match item.align[axis].0 {
        _ if item.autos(axis) > 0 => None,
        Align::Baseline => Some(0),
        Align::LastBaseline => Some(1),
        _ => None,
    }
}

/// How far it is to what an item is aligned by, from where its margins begin along an axis and from where they end. Across, that is
/// the left edge of its border box, as in Chrome 159.
fn to_baselines(
    item: &Item<'_>,
    axis: usize,
    whole: LayoutUnit,
    size: LayoutUnit,
    baselines: [Option<LayoutUnit>; 2],
    is_rtl: bool,
) -> [LayoutUnit; 2] {
    let margin = |side: usize| item.margin(side, whole).unwrap_or_default();
    let [first, last] = match axis {
        0 => [ZERO; 2],
        _ => baselines.map(|baseline| baseline.unwrap_or(size)),
    };
    let own = [
        margin(STARTS[axis]) + first,
        size - last + margin(ENDS[axis]),
    ];
    match axis == 0 && is_rtl {
        true => [own[1], own[0]],
        false => own,
    }
}

/// §12.5 step 1, "shim baseline-aligned items": how much is put before each that shares its first track with others by its first
/// baseline, or behind each that shares its last track by its last one.
fn shims(items: &[&Item<'_>], axis: usize, to: &[[LayoutUnit; 2]]) -> Vec<LayoutUnit> {
    let of = |(item, to): (&&Item<'_>, &[LayoutUnit; 2])| {
        let which = baseline_of(item, axis)?;
        Some(((which, item.lines[axis][which]), to[which]))
    };
    let all: Vec<_> = items.iter().zip(to).map(of).collect();
    let mut groups: HashMap<(usize, i32), LayoutUnit, Seeded> = HashMap::default();
    for (group, own) in all.iter().flatten() {
        let most = groups.entry(*group).or_insert(*own);
        *most = (*most).max(*own);
    }
    all.iter()
        .map(|of| of.map_or(ZERO, |(group, own)| groups[&group] - own))
        .collect()
}

/// The items of a container and where they stand, and the children that are out of the flow.
struct Inside<'a> {
    items: Vec<Item<'a>>,
    aside: Vec<(usize, BoxId, &'a BoxStyle)>,
    placed: Placed,
}

impl<'a> Inside<'a> {
    fn of(contents: &'a Contents, grid: &Grid, axes: &[Axis<'_>; 2], kids: &[BoxId]) -> Inside<'a> {
        let (mut items, mut aside) = (Vec::new(), Vec::new());
        for (at, id) in kids.iter().enumerate() {
            let node = contents.get(*id);
            let style: &BoxStyle = &node.style;
            if style.is_out_of_flow() {
                aside.push((at, *id, style));
                continue;
            }
            items.push(Item {
                at,
                id: *id,
                style,
                is_replaced: matches!(node.content, Content::Replaced(..)),
                lines: [[0; 2]; 2],
                align: aligned(grid, style, node.text.is_rtl),
                parts: sub::parts_of(contents, *id),
            });
        }
        items.sort_by_key(|item| item.style.item.order);
        let auto = Lines::default();
        let lines = items.iter().map(|item| &item.style.item.lines);
        let lines: Vec<&Lines> = lines
            .map(|lines| lines.as_deref().unwrap_or(&auto))
            .collect();
        let placed = place(grid, axes, &lines);
        for (item, lines) in items.iter_mut().zip(&placed.items) {
            item.lines = *lines;
        }
        Inside {
            items,
            aside,
            placed,
        }
    }

    fn tracks(
        &self,
        grid: &Grid,
        axes: &[Axis<'_>; 2],
        axis: usize,
        whole: Option<LayoutUnit>,
        joined: &Joined<'_>,
    ) -> Tracks {
        let lines = self.items.iter().map(|item| item.lines[axis]);
        let lines: Vec<Between> = lines.chain(joined.lines(axis)).collect();
        let there = self.placed.grid[axis];
        Tracks::new(grid, &axes[axis], axis, there, &lines, whole)
    }
}

/// How wide a gutter of the grid's own is.
fn gap(grid: &Grid, axis: usize, whole: Option<LayoutUnit>) -> LayoutUnit {
    match whole.is_some() || !grid.gaps[axis].asks() {
        true => grid.gaps[axis].get(whole.unwrap_or_default()).or_zero(),
        false => ZERO,
    }
}

impl Layouter {
    /// What all in a grid asks of its columns, but for those whose widths are found first.
    fn wants_across(
        &self,
        waits: &mut Vec<Frame>,
        contents: &Contents,
        joined: &Joined<'_>,
        columns: &Tracks,
        is_rtl: bool,
    ) -> Vec<Want> {
        let leaves = &joined.leaves;
        let found = leaves
            .iter()
            .map(|leaf| self.contribution(waits, contents, leaf.item.id));
        let found: Vec<Point> = found.map(Option::unwrap_or_default).collect();
        let to = leaves.iter().zip(&found).map(|(leaf, content)| {
            let size = content[1] - leaf.item.margins(0, ZERO);
            leaf.further(to_baselines(&leaf.item, 0, ZERO, size, [None; 2], is_rtl))
        });
        let shims = shims(&joined.items(), 0, &to.collect::<Vec<_>>());
        let each = leaves.iter().zip(found).zip(shims);
        let wants = each.map(|((leaf, content), shim)| {
            let item = &leaf.item;
            let further = leaf.further[0] + leaf.further[1];
            let content = content.map(|width| width + shim + further);
            Want {
                sets: columns.between(item.lines[0]),
                count: item.count(0),
                least: item.least((0, further), ZERO, content, columns),
                content,
            }
        });
        wants.chain(joined.wants(columns)).collect()
    }

    /// `to_baselines` of the items by a layout of each.
    fn to_baselines(
        &self,
        items: &[&Item<'_>],
        axis: usize,
        spaces: &[Space],
        found: &[FragmentId],
        is_rtl: bool,
    ) -> Vec<[LayoutUnit; 2]> {
        let each = items.iter().zip(spaces).zip(found);
        each.map(|((item, space), id)| {
            let fragment = self.get(*id);
            let (size, whole) = (fragment.size[axis], space.width);
            to_baselines(item, axis, whole, size, fragment.baselines, is_rtl)
        })
        .collect()
    }

    /// What they ask of the rows, by a layout of each and how much its baseline has it go down.
    fn wants_down(
        &self,
        joined: &Joined<'_>,
        spaces: &[Space],
        found: &[FragmentId],
        rows: &Tracks,
    ) -> Vec<Want> {
        let (leaves, items) = (&joined.leaves, joined.items());
        let to = self.to_baselines(&items, 1, spaces, found, false);
        let to = leaves.iter().zip(to).map(|(leaf, to)| leaf.further(to));
        let shims = shims(&items, 1, &to.collect::<Vec<_>>());
        let each = leaves.iter().zip(spaces).zip(found.iter().zip(shims));
        let wants = each.map(|((leaf, space), (id, shim))| {
            let item = &leaf.item;
            let further = leaf.further[0] + leaf.further[1];
            let height = self.get(*id).size[1] + item.margins(1, space.width) + shim + further;
            Want {
                sets: rows.between(item.lines[1]),
                count: item.count(1),
                least: item.least((1, further), space.width, [height; 2], rows),
                content: [height; 2],
            }
        });
        wants.chain(joined.wants(rows)).collect()
    }

    /// The columns of a grid whose content is so wide. They hold only where nothing came to `waits`.
    fn tracks_across<'a>(
        &self,
        waits: &mut Vec<Frame>,
        contents: &'a Contents,
        (grid, axes, inside): (&Grid, &[Axis<'a>; 2], &Inside<'a>),
        width: LayoutUnit,
        is_rtl: bool,
    ) -> Along {
        let gap = gap(grid, 0, Some(width));
        let joined = self.joined::<0>(waits, contents, (axes, inside), gap, is_rtl, None);
        let mut columns = inside.tracks(grid, axes, 0, Some(width), &joined);
        let wants = self.wants_across(waits, contents, &joined, &columns, is_rtl);
        let is_open = matches!(grid.content[0].0, Align::Normal | Align::Stretch);
        columns.size(&wants, Room::Of(width), is_open);
        drawn(&columns, grid.content[0], width, !is_rtl)
    }

    /// The number of what a subgrid is told.
    fn give(&mut self, given: Given) -> GivenId {
        if let Some(known) = self.given_numbers.get(&given) {
            return *known;
        }
        let given = Arc::new(given);
        self.given.push(given.clone());
        let id = GivenId(self.given.len() as u32);
        self.given_numbers.insert(given, id);
        id
    }

    fn given(&self, id: GivenId) -> Option<Arc<Given>> {
        let at = (id.0 as usize).checked_sub(1)?;
        Some(self.given[at].clone())
    }

    /// Puts the items of a container into its `state`: how far down from its upper edge they make it go where nothing says its height,
    /// or the frames that are to run before this is asked again.
    pub(crate) fn grid(
        &mut self,
        contents: &Contents,
        state: &mut State,
        space: Space,
        kids: &[BoxId],
        is_rtl: bool,
    ) -> Result<LayoutUnit, Vec<Frame>> {
        let own = state.style.clone();
        let grid = own.grid.as_ref().expect("a grid says how it lays out");
        let (width, height) = (state.inner.width, state.inner.height);
        let around = state.edges[TOP] + state.edges[BOTTOM] + state.bars[1];
        let of = |size: &Size| {
            let said = said(&own, size, 1, space, &state.edges)?;
            Some((said - around).or_zero())
        };
        let room = height
            .or_else(|| of(&own.most[1]))
            .map(|room| (room, false))
            .or_else(|| of(&own.least[1]).map(|room| (room, true)));
        let fills = [
            repeated(grid, 0, Some((width, false))),
            repeated(grid, 1, room),
        ];
        let given = space.given.map(|id| self.given(id));
        let axes = [0, 1].map(|axis: usize| match &given[axis] {
            Some(given) => Axis::within(grid, axis, given.count, given.around.clone()),
            None => Axis::new(grid, axis, fills[axis]),
        });
        let inside = Inside::of(contents, grid, &axes, kids);
        let items: Vec<&Item<'_>> = inside.items.iter().collect();
        let is_open = matches!(grid.content[1].0, Align::Normal | Align::Stretch);

        let mut waits = Vec::new();
        let across = match &given[0] {
            Some(given) => given.along.clone(),
            None => self.tracks_across(
                &mut waits,
                contents,
                (&**grid, &axes, &inside),
                width,
                is_rtl,
            ),
        };
        if !waits.is_empty() {
            return Err(waits);
        }

        // §12.1 step 2, "resolve the sizes of the grid rows".
        let (down, over) = match &given[1] {
            Some(given) => {
                let own = given.along.ends().map_or(ZERO, |ends| ends[1]);
                (given.along.clone(), height.unwrap_or(own))
            }
            None => {
                let (of, gap) = ((&axes, &inside), gap(grid, 1, height));
                let known = Some(&across);
                let joined = self.joined::<1>(&mut waits, contents, of, gap, is_rtl, known);
                if !waits.is_empty() {
                    return Err(waits);
                }
                let mut rows = inside.tracks(grid, &axes, 1, height, &joined);
                let (mut spaces, mut found) = (Vec::new(), Vec::new());
                for leaf in &joined.leaves {
                    let height = rows.said(leaf.item.lines[1]);
                    let height = height.map(|of| of - leaf.further[0] - leaf.further[1]);
                    let around = Space {
                        is_rtl: leaf.is_rtl,
                        ..state.inner
                    };
                    let mut space = leaf.item.space(around, leaf.width, height);
                    if let Some(given) = &leaf.given {
                        space.given[0] = self.give(given.clone());
                    }
                    found.extend(self.wanted(&mut waits, leaf.item.id, space));
                    spaces.push(space);
                }
                if !waits.is_empty() {
                    return Err(waits);
                }
                let wants = self.wants_down(&joined, &spaces, &found, &rows);
                rows.size(&wants, height.map_or(Room::Open, Room::Of), is_open);
                let over = height.unwrap_or_else(|| {
                    let content = rows.sum();
                    let over = state.outer_height(space, content + around) - around;
                    // With the height that comes of it percentages are known, and there is room that is shared out.
                    if over != content || grid.asks(1) {
                        rows = inside.tracks(grid, &axes, 1, Some(over), &joined);
                        let wants = self.wants_down(&joined, &spaces, &found, &rows);
                        rows.size(&wants, Room::Of(over), is_open);
                    }
                    over
                });
                (drawn(&rows, grid.content[1], over, true), over)
            }
        };

        // §12 step 4: "lay out the grid items into their respective containing blocks".
        let (mut spaces, mut found) = (Vec::new(), Vec::new());
        for item in &items {
            let [[left, right], [top, bottom]] =
                [across.area(item.lines[0]), down.area(item.lines[1])];
            let mut own = item.space(state.inner, right - left, Some(bottom - top));
            for axis in (0..2).filter(|axis| item.parts[*axis]) {
                let along = [&across, &down][axis];
                let of = (axis, right - left, is_rtl);
                own.given[axis] = self.give(sub::given(contents, item, &axes[axis], along, of));
            }
            found.extend(self.wanted(&mut waits, item.id, own));
            spaces.push(own);
        }
        if !waits.is_empty() {
            return Err(waits);
        }

        let corner = STARTS.map(|side| state.edges[side]);
        let mut places = vec![([ZERO; 2], None); kids.len()];
        let mut areas = vec![Area::default(); kids.len()];
        let shims = [0, 1].map(|axis: usize| {
            let to = self.to_baselines(&items, axis, &spaces, &found, is_rtl);
            shims(&items, axis, &to)
        });
        for (number, item) in items.iter().enumerate() {
            let (id, whole) = (found[number], spaces[number].width);
            let fragment = self.get(id);
            let mut at = corner;
            for axis in 0..2 {
                let [from, to] = [&across, &down][axis].area(item.lines[axis]);
                let [area_at, area_size] = &mut areas[item.at];
                area_size[axis] = to - from;
                area_at[axis] = corner[axis]
                    + match axis == 0 && is_rtl {
                        true => width - to,
                        false => from,
                    };
                let free = to - from - fragment.size[axis] - item.margins(axis, whole);
                // In a text that goes to the left an axis begins at the right.
                let is_turned = axis == 0 && is_rtl;
                let first = if is_turned { ENDS } else { STARTS }[axis];
                let first = item.margin(first, whole);
                let shift = match (item.autos(axis), baseline_of(item, axis)) {
                    (0, Some(0)) => shims[axis][number],
                    (0, Some(_)) => free - shims[axis][number],
                    (0, _) => distributed(item.align[axis], free, 1, false, !is_turned).at(0),
                    (count, _) if free > ZERO && first.is_none() => free.over(count),
                    _ => ZERO,
                };
                let own = from + shift + first.unwrap_or_default();
                at[axis] += match is_turned {
                    true => width - own - fragment.size[0],
                    false => own,
                };
            }
            let at = shifted(item.style, at, spaces[number]);
            state.reaches(at, fragment.extent());
            places[item.at] = (at, Some(id));
        }
        // §5.3 Scrollable Grid Overflow: the padding stands behind the tracks, not behind items that go out of them.
        if let Some([first, last]) = across.ends() {
            let ends = match is_rtl {
                true => [width - last, width - first],
                false => [first, last],
            };
            state.goes(ends.map(|end| corner[0] + end));
        }
        state.end = down.ends().map(|ends| corner[1] + ends[1]);
        // §10.2: a child that is out of the flow stands as if it were alone in the content box, or in Chrome 159 in what holds it if
        // that is the container.
        for (at, id, style) in &inside.aside {
            let align = aligned(grid, style, contents.get(*id).text.is_rtl);
            let of = |axis: usize| edge(align[axis].0, false, axis == 1 || !is_rtl);
            let mut ends = [of(0), of(1)];
            if is_rtl {
                ends[0] = match ends[0] {
                    Edge::Start => Edge::End,
                    Edge::Center => Edge::Center,
                    Edge::End => Edge::Start,
                };
            }
            places[*at].0 = corner;
            state.loose.push(Loose {
                way: Way::default().behind(*at as u32),
                id: *id,
                is_fixed: style.position == Position::Fixed,
                is_top: style.is_top,
                stand: Stand {
                    at: corner,
                    size: [width, over],
                    ends,
                },
            });
        }
        for (at, (by, id)) in places.iter().enumerate() {
            if let Some(id) = id {
                let loose = self.get(*id).loose.iter();
                let within = loose.map(|loose| loose.within(at as u32, *by));
                state.loose.extend(within);
            }
        }
        state.kids = places;
        state.baselines = self.grid_baselines(state, &items);
        state.drawn = Some(Arc::new(Drawn {
            fills,
            axes: [across, down],
            given,
            areas,
        }));
        Ok(state.edges[TOP] + over)
    }

    /// §11.6 Grid Container Baselines. As in Chrome 159 the first item in grid order counts even if its baseline is made of its edge.
    fn grid_baselines(&self, state: &State, items: &[&Item<'_>]) -> [Option<LayoutUnit>; 2] {
        [0, 1].map(|which: usize| {
            let rows = items.iter().map(|item| item.lines[1][which]);
            let row = if which == 0 { rows.min() } else { rows.max() }?;
            // The lines of that row.
            let lines = [row - which as i32, row + 1 - which as i32];
            let shared = [which, 1 - which].into_iter().find_map(|which| {
                let is_one = |item: &&&Item<'_>| {
                    baseline_of(item, 1) == Some(which) && item.lines[1][which] == lines[which]
                };
                Some((items.iter().find(is_one)?, which))
            });
            let inside = items.iter().filter(|item| item.lines[1][which] == row);
            let (item, which) = shared.or_else(|| {
                let end = match which {
                    0 => inside.min_by_key(|item| item.lines[0][0]),
                    _ => inside.max_by_key(|item| item.lines[0][0]),
                };
                Some((end?, which))
            })?;
            let (at, id) = &state.kids[item.at];
            let fragment = self.get(id.expect("an item is in the flow"));
            Some(at[1] + fragment.baselines[which].unwrap_or(fragment.size[1]))
        })
    }

    /// How wide the content of a container is with each line cut where it may be and with none. An error has the frames that find what
    /// it needs first.
    pub(crate) fn grid_widths(
        &self,
        contents: &Contents,
        id: BoxId,
        kids: &[BoxId],
    ) -> Result<Point, Vec<Frame>> {
        let style = &contents.get(id).style;
        let grid = style.grid.as_ref().expect("a grid says how it lays out");
        let axes = sub::axes_of(style, grid, [false; 2], |_| {
            unreachable!("it is no subgrid")
        });
        let inside = Inside::of(contents, grid, &axes, kids);
        let mut waits = Vec::new();
        let is_rtl = contents.get(id).text.is_rtl;
        let (of, gap) = ((&axes, &inside), gap(grid, 0, None));
        let joined = self.joined::<0>(&mut waits, contents, of, gap, is_rtl, None);
        let columns = inside.tracks(grid, &axes, 0, None, &joined);
        let wants = self.wants_across(&mut waits, contents, &joined, &columns, is_rtl);
        if !waits.is_empty() {
            return Err(waits);
        }
        Ok([Room::Least, Room::Most].map(|room| {
            let mut columns = inside.tracks(grid, &axes, 0, None, &joined);
            columns.size(&wants, room, false);
            columns.sum()
        }))
    }
}

/// §10.1 With a Grid Container as Containing Block: from line to line where a box says them and they are there, and else to the edges of
/// the padding box.
pub(crate) fn around(
    grid: &Grid,
    drawn: &Drawn,
    lines: &Lines,
    [mut corner, mut size]: Area,
    [from, extent]: Area,
    is_rtl: bool,
) -> Area {
    for axis in 0..2 {
        let along = &drawn.axes[axis];
        let of = match &drawn.given[axis] {
            Some(given) => Axis::within(grid, axis, given.count, given.around.clone()),
            None => Axis::new(grid, axis, drawn.fills[axis]),
        };
        let own = of.around(&lines[axis], along.there());
        let start = own[0].map(|line| along.start(line));
        let end = own[1].map(|line| along.end(line));
        let [start, end] = match axis == 0 && is_rtl {
            true => [end, start].map(|of| of.map(|of| extent[0] - of)),
            false => [start, end],
        };
        let last = corner[axis] + size[axis];
        corner[axis] = start.map_or(corner[axis], |start| from[axis] + start);
        let end = end.map_or(last, |end| from[axis] + end);
        size[axis] = (end - corner[axis]).or_zero();
    }
    [corner, size]
}
