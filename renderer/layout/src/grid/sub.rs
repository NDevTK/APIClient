//! css-grid-2 §9 Subgrids: grids whose tracks along an axis are some of those of the grid around them. What is in one asks for the size of
//! these tracks as the items of the grid around do, with the edges of the subgrid as a further margin, and the subgrid is laid out in what
//! came of it.
//!
//! Residual. Not covered: a baseline that items of a subgrid share with items beside the subgrid, whose places the subgrid finds alone; and
//! a subgrid that repeats tracks of its other axis by a height that is a share, in what the grid around asks of it. The next diff builds:
//! what comes before each baseline in `Given`, beside the tracks. Absence shows as: a heading in a card that stands higher than the one in
//! the card beside it, where both say `align-items: baseline`.

use super::placement::{Around, Axis, Between};
use super::style::Grid;
use super::tracks::{Set, Tracks, Want};
use super::{ENDS, Inside, Item, Row, STARTS, ZERO, repeated};
use crate::flow::{Frame, Layouter, bars, bordered, edges};
use crate::fragment::Point;
use crate::store::{BoxId, Contents};
use crate::style::{BoxStyle, Size};
use crate::tree::Content;
use crate::unit::LayoutUnit;

/// The tracks of a grid along an axis, from the corner of its content box.
#[derive(Clone, PartialEq, Eq, Hash, Default, Debug)]
pub struct Along {
    pub rows: Vec<Row>,
    /// Of a subgrid: how much a gutter of its own takes from the track at each side of it, its last line, and where its content box ends.
    half: LayoutUnit,
    size: Option<(i32, LayoutUnit)>,
}

/// What a subgrid is told of an axis.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Given {
    pub along: Along,
    pub count: u32,
    pub around: Around,
}

/// The number of one, or none of a grid that has tracks of its own along the axis.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug)]
pub struct GivenId(pub(crate) u32);

/// Where a subgrid stands in the content box of the grid around it, along an axis.
pub(super) struct Stands {
    /// The lines of that one which it goes over, and from where to where its own content box goes.
    pub lines: Between,
    pub ends: Point,
    /// Its lines are counted from the other side.
    pub is_turned: bool,
    /// None is that of the grid around it.
    pub gap: Option<LayoutUnit>,
}

impl Along {
    pub fn new(rows: Vec<Row>) -> Along {
        Along {
            rows,
            ..Along::default()
        }
    }

    /// From where to where an area goes.
    pub fn area(&self, [start, end]: Between) -> Point {
        let first = self.rows.partition_point(|row| row.lines[1] <= start);
        let last = self.rows.partition_point(|row| row.lines[1] < end);
        let from = self.rows[first].edge(start, false) + self.half;
        let to = self.rows[last].edge(end, true) - self.half;
        match self.size {
            None => [from, to],
            Some((count, size)) => [
                if start == 0 { ZERO } else { from },
                if end == count { size } else { to },
            ],
        }
    }

    /// The gutter between two tracks, as it is seen.
    pub fn gap(&self) -> LayoutUnit {
        let own = self.rows.first().map_or(ZERO, |row| row.gap);
        own + self.half + self.half
    }

    /// From where to where the tracks go.
    pub fn ends(&self) -> Option<Point> {
        let (first, last) = (self.rows.first()?, self.rows.last()?);
        Some(match self.size {
            None => [first.from, last.to],
            Some((_, size)) => [ZERO, size],
        })
    }

    /// The first line that there is, and the last one.
    pub fn there(&self) -> Between {
        match (self.size, self.rows.first(), self.rows.last()) {
            (Some((count, _)), ..) => [0, count],
            (None, Some(first), Some(last)) => [first.lines[0], last.lines[1]],
            _ => [0; 2],
        }
    }

    /// Where the track behind a line begins, for a box that is out of the flow: at the ends of the grid nothing is behind the line or before it.
    pub fn start(&self, line: i32) -> LayoutUnit {
        match self.size {
            Some(_) if line == 0 => ZERO,
            Some((count, size)) if line == count => size,
            _ => {
                let row = self.rows.iter().rev().find(|row| line >= row.lines[0]);
                row.map_or(ZERO, |row| row.edge(line, false) + self.half)
            }
        }
    }

    /// Where the track before a line ends.
    pub fn end(&self, line: i32) -> LayoutUnit {
        match self.size {
            Some(_) if line == 0 => ZERO,
            Some((count, size)) if line == count => size,
            _ => {
                let row = self.rows.iter().find(|row| line <= row.lines[1]);
                row.map_or(ZERO, |row| row.edge(line, true) - self.half)
            }
        }
    }

    /// The tracks that a subgrid has of these.
    pub(super) fn part(&self, of: &Stands) -> Along {
        let ([start, end], [from, to]) = (of.lines, of.ends);
        let rows = self.rows.iter();
        let rows = rows.filter(|row| row.lines[0] < end && row.lines[1] > start);
        let rows = rows.map(|row| match of.is_turned {
            false => Row {
                lines: row.lines.map(|line| line - start),
                from: row.from - from,
                to: row.to - from,
                ..row.clone()
            },
            true => {
                let count = (row.lines[1] - row.lines[0]) as usize;
                let all = row.sizes.len();
                let sizes = (0..all.min(count)).map(|at| row.sizes[(count - 1 - at) % all]);
                Row {
                    lines: [end - row.lines[1], end - row.lines[0]],
                    from: to - row.to,
                    to: to - row.from,
                    sizes: sizes.collect(),
                    gap: row.gap,
                }
            }
        });
        let mut rows: Vec<Row> = rows.collect();
        rows.sort_by_key(|row| row.lines[0]);
        let further = of.gap.map_or(ZERO, |gap| (gap - self.gap()).over(2));
        Along {
            rows,
            half: self.half + further,
            size: Some((end - start, (to - from).or_zero())),
        }
    }
}

/// Along which axes an item asks for the tracks of the grid around it.
pub(super) fn parts_of(contents: &Contents, id: BoxId) -> [bool; 2] {
    let node = contents.get(id);
    match (&node.content, &node.style.grid) {
        (Content::Grid(_), Some(grid)) if !grid.is_apart => {
            [0, 1].map(|axis: usize| grid.subgrid[axis].is_some())
        }
        _ => [false; 2],
    }
}

/// How far it is from where the margins of a box begin to its content, at the start of an axis and at its end: across in a text that goes to
/// the left that is the right one. `wholes`: what its paddings are shares of, as `Space::whole`.
pub(super) fn sides(
    style: &BoxStyle,
    (axis, wholes, is_rtl): (usize, Point, bool),
    is_bar_left: bool,
) -> Point {
    let own = edges(style, wholes);
    let bar = bars(style.overflow, &style.bars, [false; 2])[axis];
    let of = |side: usize| {
        let margin = style.margin[side].as_ref();
        own[side] + margin.map_or(ZERO, |margin| margin.get(wholes[0]))
    };
    let mut both = [of(STARTS[axis]), of(ENDS[axis])];
    both[usize::from(axis == 1 || !is_bar_left)] += bar;
    match axis == 0 && is_rtl {
        true => [both[1], both[0]],
        false => both,
    }
}

/// The lines of a subgrid, where `parts` says along which axes it is one. Those of the other axis go by what its style says alone.
pub(super) fn axes_of<'a>(
    style: &BoxStyle,
    grid: &'a Grid,
    parts: [bool; 2],
    around: impl Fn(usize) -> (u32, Around),
) -> [Axis<'a>; 2] {
    let own = edges(style, [ZERO; 2]);
    [0, 1].map(|axis: usize| {
        if parts[axis] {
            let (count, around) = around(axis);
            return Axis::within(grid, axis, count, around);
        }
        let sides = own[STARTS[axis]] + own[ENDS[axis]];
        let inner = |size: &Size| match size {
            Size::Of(length) if !length.asks() => {
                Some((bordered(style, length.get(ZERO), sides) - sides).or_zero())
            }
            _ => None,
        };
        let room = inner(&style.size[axis])
            .or_else(|| inner(&style.most[axis]))
            .map(|room| (room, false))
            .or_else(|| inner(&style.least[axis]).map(|room| (room, true)));
        Axis::new(grid, axis, repeated(grid, axis, room))
    })
}

/// What a subgrid is told of an axis: `along` are the tracks of the grid around it, whose lines are those of
/// `axis`, and `width` is that of its area there.
pub(super) fn given(
    contents: &Contents,
    item: &Item<'_>,
    of: &Axis<'_>,
    along: &Along,
    (axis, width, is_rtl): (usize, LayoutUnit, bool),
) -> Given {
    let node = contents.get(item.id);
    let grid = node.style.grid.as_ref().expect("a subgrid is a grid");
    let lines = item.lines[axis];
    let is_turned = axis == 0 && node.text.is_rtl != is_rtl;
    let [first, last] = sides(&node.style, (axis, [width; 2], is_rtl), node.text.is_rtl);
    let [from, to] = along.area(lines);
    let content = to - from - first - last;
    let gap = grid.gaps[axis].get(content.or_zero()).or_zero();
    Given {
        along: along.part(&Stands {
            lines,
            ends: [from + first, to - last],
            is_turned,
            gap: (!grid.is_gap_normal[axis]).then_some(gap),
        }),
        count: item.count(axis),
        around: of.around_of(lines, is_turned),
    }
}

/// A grid that has the tracks of the outermost one as its own along an axis, or that one itself.
struct Level<'a> {
    axes: [Axis<'a>; 2],
    items: Vec<Item<'a>>,
    /// The lines of the outermost grid that it goes over, or none of that one. Its own may be counted from the end.
    lines: Option<Between>,
    is_turned: bool,
    is_rtl: bool,
    /// How much further those of its items ask for that stand at its edges, and the others at each side.
    outer: Point,
    inner: LayoutUnit,
    gap: LayoutUnit,
    /// Down: its columns.
    across: Option<Along>,
}

/// An item that asks for the tracks of the outermost grid, with its lines along the axis as those of that one.
pub(super) struct Leaf<'a> {
    pub item: Item<'a>,
    /// What it asks for beside its own size and its margins, before it and behind it.
    pub further: Point,
    /// Down: how wide its area is, what it has of the columns where it is a subgrid of these alone, and which way the text goes around it.
    pub width: LayoutUnit,
    pub given: Option<Given>,
    pub is_rtl: bool,
}

impl Leaf<'_> {
    pub fn further(&self, to: Point) -> Point {
        [to[0] + self.further[0], to[1] + self.further[1]]
    }
}

/// All that asks for the size of the tracks along an axis.
pub(super) struct Joined<'a> {
    pub leaves: Vec<Leaf<'a>>,
    /// The edges of subgrids: the track that each stands in, and how much it asks for.
    edges: Vec<(i32, LayoutUnit)>,
}

impl<'a> Joined<'a> {
    pub fn items(&self) -> Vec<&Item<'a>> {
        self.leaves.iter().map(|leaf| &leaf.item).collect()
    }

    /// The lines that something begins or ends at.
    pub fn lines(&self, axis: usize) -> impl Iterator<Item = Between> + '_ {
        let leaves = self.leaves.iter().map(move |leaf| leaf.item.lines[axis]);
        leaves.chain(self.edges.iter().map(|(at, _)| [*at, at + 1]))
    }

    /// What the edges ask for. As in Chrome 159 a track whose least size is a length does not grow by them.
    pub fn wants<'t>(&'t self, tracks: &'t Tracks) -> impl Iterator<Item = Want> + 't {
        let wants = self.edges.iter().map(|(at, size)| Want {
            sets: tracks.between([*at, at + 1]),
            count: 1,
            least: *size,
            content: [*size; 2],
        });
        wants.filter(|want| {
            let sets = &tracks.sets[want.sets.clone()];
            !sets.iter().any(Set::is_least_said)
        })
    }
}

impl Layouter {
    /// Everything in a grid that asks for its tracks along an axis, whose gutters are so wide: its items, and in place of a subgrid what is in
    /// that. `known`: its columns, which the rows are asked for by. It holds only where nothing came to `waits`.
    ///
    /// The columns of a subgrid of rows are found on the way: the axis is a constant, so that no call leads back here.
    pub(super) fn joined<'a, const AXIS: usize>(
        &self,
        waits: &mut Vec<Frame>,
        contents: &'a Contents,
        (axes, inside): (&[Axis<'a>; 2], &Inside<'a>),
        gap: LayoutUnit,
        is_rtl: bool,
        known: Option<&Along>,
    ) -> Joined<'a> {
        let axis = AXIS;
        debug_assert_eq!(known.is_some(), axis == 1);
        let mut joined = Joined {
            leaves: Vec::new(),
            edges: Vec::new(),
        };
        let mut open = vec![Level {
            axes: axes.clone(),
            items: inside.items.clone(),
            lines: None,
            is_turned: false,
            is_rtl,
            outer: [ZERO; 2],
            inner: ZERO,
            gap,
            across: known.cloned(),
        }];
        while let Some(level) = open.pop() {
            for item in &level.items {
                let own = item.lines[axis];
                let lines = match level.lines {
                    None => own,
                    Some([_, last]) if level.is_turned => [last - own[1], last - own[0]],
                    Some([first, _]) => own.map(|line| first + line),
                };
                let further = [0, 1].map(|end: usize| match level.lines {
                    Some(all) if all[end] == lines[end] => level.outer[end],
                    _ => level.inner,
                });
                let area = level.across.as_ref().map(|along| along.area(item.lines[0]));
                let width = area.map_or(ZERO, |[from, to]| to - from);
                // What it is told of its columns, where the rows are asked for.
                let columns = level.across.as_ref().filter(|_| item.parts[0]);
                let columns = columns.map(|along| {
                    let of = (0, width, level.is_rtl);
                    given(contents, item, &level.axes[0], along, of)
                });
                let mut leaf = Leaf {
                    item: item.clone(),
                    further,
                    width,
                    given: columns,
                    is_rtl: level.is_rtl,
                };
                leaf.item.lines[axis] = lines;
                if !item.parts[axis] {
                    joined.leaves.push(leaf);
                    continue;
                }
                let node = contents.get(item.id);
                let (Content::Grid(kids), Some(grid)) = (&node.content, &node.style.grid) else {
                    unreachable!("a subgrid is a grid");
                };
                let own_rtl = node.text.is_rtl;
                let sides = |axis: usize, is_rtl: bool| {
                    sides(&node.style, (axis, [width; 2], is_rtl), own_rtl)
                };
                let edges = sides(axis, is_rtl);
                let outer = [0, 1].map(|end: usize| further[end] + edges[end]);
                let ends = match item.count(axis) {
                    1 => vec![(lines[0], outer[0] + outer[1])],
                    _ => vec![(lines[0], outer[0]), (lines[1] - 1, outer[1])],
                };
                let ends = ends.into_iter().filter(|(_, size)| *size > ZERO);
                joined.edges.extend(ends);
                let around = |of: usize| {
                    let is_turned = of == 0 && own_rtl != level.is_rtl;
                    let around = level.axes[of].around_of(item.lines[of], is_turned);
                    (item.count(of), around)
                };
                let axes = axes_of(&node.style, grid, item.parts, around);
                let inside = Inside::of(contents, grid, &axes, kids);
                let gap = match grid.is_gap_normal[axis] {
                    true => level.gap,
                    false => super::gap(grid, axis, None),
                };
                let across = match leaf.given {
                    Some(given) => Some(given.along),
                    None if AXIS == 1 => {
                        let [first, last] = sides(0, level.is_rtl);
                        let width = (width - first - last).or_zero();
                        let of = (&**grid, &axes, &inside);
                        Some(self.tracks_across(waits, contents, of, width, own_rtl))
                    }
                    None => None,
                };
                open.push(Level {
                    items: inside.items,
                    axes,
                    lines: Some(lines),
                    is_turned: (axis == 0 && own_rtl != level.is_rtl) != level.is_turned,
                    is_rtl: own_rtl,
                    outer,
                    inner: level.inner + (gap - level.gap).over(2),
                    gap,
                    across,
                });
            }
        }
        joined
    }
}
