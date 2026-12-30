//! css-position-3 §4 Absolute Positioning Layout Model: the size and the place of a box that is out of the flow, in what holds it.
//!
//! The fragment of the box that it stands in says where it would stand, and that goes up from fragment to fragment to the one that is
//! its containing block, which lays it out once its own size is known. So a fragment names no box around it, and one that is found
//! again holds wherever it is.
//!
//! Residual. Not covered: a box whose containing block is given by an anchor. The next diff builds: css-anchor-position-1. Absence shows as:
//! a menu that stands at the corner of the window.

use crate::floats::BesideId;
use crate::flow::{
    Frame, Layouter, Run, Set, Space, bars, bordered, edges, replaced_size, said_height,
};
use crate::form;
use crate::fragment::{Away, Edge, FragmentId, Loose, Point};
use crate::grid::GivenId;
use crate::place::Area;
use crate::store::{BoxId, Contents};
use crate::style::{Align, Aligned, BOTTOM, BoxStyle, ItemStyle, LEFT, Length, RIGHT, Size, TOP};
use crate::tree::Content;
use crate::unit::LayoutUnit;

const STARTS: [usize; 2] = [LEFT, TOP];
const ENDS: [usize; 2] = [RIGHT, BOTTOM];

/// A box that waits for its containing block, and that.
#[derive(Clone)]
pub(crate) struct Waits {
    pub loose: Loose,
    pub around: Area,
    /// The text of the containing block runs from the right to the left.
    pub is_rtl: bool,
    /// Its containing block scrolls to what goes over its end.
    pub scrolls: bool,
}

/// The boxes that one box holds, being laid out one after the other.
pub(crate) struct Placing {
    waits: Vec<Waits>,
    /// The containing block that it is to what is fixed in them, if it is one.
    fixed: Option<(Area, bool)>,
    is_window: bool,
    /// How many are begun, and how the one that was begun last stands.
    at: usize,
    now: Option<Stands>,
    placed: Placed,
}

/// What became of them.
#[derive(Default)]
pub(crate) struct Placed {
    pub away: Vec<Away>,
    /// Those in them that others hold.
    pub loose: Vec<Loose>,
}

/// How a box stands along each axis, but for its size.
struct Stands {
    /// The corner and the size of its containing block, and what its insets take of that at both ends.
    corner: Point,
    size: Point,
    insets: [[LayoutUnit; 2]; 2],
    margin: [[Option<LayoutUnit>; 2]; 2],
    ends: [Edge; 2],
    /// Neither inset is `auto`.
    is_between: [bool; 2],
    /// css-align-3 §4.4: how each axis has it where it is larger than its room.
    over: [Over; 2],
    /// Where the containing block has its start.
    starts: [Edge; 2],
    /// How far what holds it goes to its ends for a box that is not to go out of it.
    limits: [[LayoutUnit; 2]; 2],
}

/// css-align-3 §4.4.1.2 Self-Alignment for Absolutely Positioned Boxes.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Over {
    /// As it is aligned.
    Unsafe,
    /// It begins where its room does.
    Safe,
    /// Said by none of the words: it is moved until it goes out of what holds it no more, or no further than it has to.
    Unsaid,
}

/// The edge that a word has a box at in the axis 0 across or 1 down, for a containing block whose text goes from the right.
fn edge(item: &ItemStyle, axis: usize, is_rtl: bool) -> Edge {
    let align = [item.justify, item.align][axis].map_or(Align::Normal, |of| of.0);
    let is_low = axis == 0 && is_rtl;
    let is_own = axis == 1 || item.is_rtl == is_rtl;
    let is_end = match align {
        Align::Center => return Edge::Center,
        Align::End | Align::FlexEnd | Align::LastBaseline => true,
        Align::SelfStart => !is_own,
        Align::SelfEnd => is_own,
        Align::Left => is_low,
        Align::Right => !is_low,
        _ => false,
    };
    if is_end != is_low {
        Edge::End
    } else {
        Edge::Start
    }
}

/// The same in the static-position rectangle of a block, whose `justify-items` this is. Chrome 159 has `left` be the start and `right` the
/// end there, of a text from the right too, and nothing of `align-items`.
/// `in_line`: `self-start` is the left there for a text from the left, wherever the line begins.
pub(crate) fn ends(
    item: &ItemStyle,
    justify: Option<Aligned>,
    is_rtl: bool,
    in_line: bool,
) -> [Edge; 2] {
    let justify = item.justify.or(justify);
    let item = &ItemStyle {
        justify,
        is_rtl: item.is_rtl != (in_line && is_rtl),
        ..item.clone()
    };
    let across = match justify {
        Some((Align::Left, _)) => is_rtl,
        Some((Align::Right, _)) => !is_rtl,
        _ => return [edge(item, 0, is_rtl), edge(item, 1, false)],
    };
    let across = if across { Edge::End } else { Edge::Start };
    [across, edge(item, 1, false)]
}

impl Placing {
    pub fn new(waits: Vec<Waits>, fixed: Option<(Area, bool)>, is_window: bool) -> Placing {
        Placing {
            waits,
            fixed,
            is_window,
            at: 0,
            now: None,
            placed: Placed::default(),
        }
    }
}

impl Stands {
    /// §3.5.1 Resolving auto Insets and §3.5.2 Resolving Overconstrained Insets.
    fn of(style: &BoxStyle, waits: &Waits) -> Stands {
        let ([corner, size], stand) = (waits.around, &waits.loose.stand);
        let zero = LayoutUnit::ZERO;
        let is_rtl = waits.is_rtl;
        let mut stands = Stands {
            corner,
            size,
            insets: [[zero; 2]; 2],
            margin: [0, 1].map(|axis: usize| {
                [STARTS[axis], ENDS[axis]].map(|side| {
                    let margin = style.margin[side].as_ref();
                    margin.map(|margin| margin.get(size[0]))
                })
            }),
            ends: [Edge::Start; 2],
            is_between: [false; 2],
            over: [Over::Unsafe; 2],
            starts: [if is_rtl { Edge::End } else { Edge::Start }, Edge::Start],
            limits: match (waits.scrolls, is_rtl) {
                (false, _) => [[zero; 2]; 2],
                (true, false) => [[zero, -LayoutUnit::MAX]; 2],
                (true, true) => [[-LayoutUnit::MAX, zero], [zero, -LayoutUnit::MAX]],
            },
        };
        for axis in 0..2 {
            let inset = |side: usize| {
                style.inset[side]
                    .as_ref()
                    .map(|inset| inset.get(size[axis]))
            };
            // Where its edges would be from those of the containing block.
            let near = stand.at[axis] - corner[axis];
            let far = size[axis] - near - stand.size[axis];
            let align = [style.item.justify, style.item.align][axis];
            let is_safe = align.is_some_and(|(_, is_safe)| is_safe);
            let over = if is_safe { Over::Safe } else { Over::Unsafe };
            let (start, end, edge, over) = match (inset(STARTS[axis]), inset(ENDS[axis])) {
                (None, None) => match stand.ends[axis] {
                    Edge::Start => (near, zero, Edge::Start, over),
                    Edge::End => (zero, far, Edge::End, over),
                    Edge::Center => {
                        let near = near + stand.size[axis].half();
                        let far = size[axis] - near;
                        let twice = |of: LayoutUnit| size[axis] - (of + of);
                        match near <= far {
                            true => (zero, twice(near), Edge::Center, over),
                            false => (twice(far), zero, Edge::Center, over),
                        }
                    }
                },
                (Some(start), None) => (start, zero, Edge::Start, Over::Unsafe),
                (None, Some(end)) => (zero, end, Edge::End, Over::Unsafe),
                (Some(start), Some(end)) => {
                    stands.is_between[axis] = true;
                    let is_said = matches!(align, None | Some((Align::Normal, _)))
                        || style.item.is_unsafe[axis];
                    let over = if is_safe || is_said {
                        over
                    } else {
                        Over::Unsaid
                    };
                    (start, end, edge(&style.item, axis, is_rtl), over)
                }
            };
            // The weaker one gives way where nothing is left between them.
            let less = (size[axis] - start - end).min(zero);
            let weaker = match stands.is_between[axis] {
                true => stands.starts[axis],
                false => edge,
            };
            stands.insets[axis] = match weaker {
                Edge::End => [start + less, end],
                _ => [start, end + less],
            };
            (stands.ends[axis], stands.over[axis]) = (edge, over);
        }
        stands
    }

    fn room(&self, axis: usize) -> LayoutUnit {
        let [start, end] = self.insets[axis];
        self.size[axis] - start - end
    }

    fn margins(&self, axis: usize) -> LayoutUnit {
        let [start, end] = self.margin[axis];
        start.unwrap_or_default() + end.unwrap_or_default()
    }

    /// §4.2 Auto Margins and §4.3 Self-Alignment: the corner of the box once its size is known.
    fn corner(&self, size: Point) -> Point {
        [0, 1].map(|axis: usize| self.corner[axis] + self.place(axis, size[axis]))
    }

    /// How far from the start of the containing block its border box is.
    fn place(&self, axis: usize, size: LayoutUnit) -> LayoutUnit {
        let zero = LayoutUnit::ZERO;
        let [near, far] = self.insets[axis];
        let rest = self.room(axis) - size - self.margins(axis);
        let is_rtl = self.starts[axis] == Edge::End;
        if self.is_between[axis] {
            match self.margin[axis] {
                [None, None] if axis == 0 && rest < zero => {
                    return if is_rtl { near + rest } else { near };
                }
                [None, None] => return near + rest.half(),
                [None, Some(_)] => return near + rest,
                [Some(start), None] => return near + start,
                _ => {}
            }
        }
        // From here on it is that of the margin box.
        let whole = size + self.margins(axis);
        let is_over = rest < zero;
        let edge = match self.over[axis] {
            Over::Safe if is_over => self.starts[axis],
            _ => self.ends[axis],
        };
        let mut at = match edge {
            Edge::Start => near,
            Edge::Center => near + rest.half(),
            Edge::End => near + rest,
        };
        if self.over[axis] == Over::Unsaid {
            let [least, most] = match is_over {
                true => [
                    near.min(self.limits[axis][0]),
                    far.min(self.limits[axis][1]),
                ],
                false => [near, far],
            };
            let last = self.size[axis] - most - whole;
            // The start of what holds it counts more.
            at = match is_rtl {
                true => at.max(least).min(last),
                false => at.min(last).max(least),
            };
        }
        at + self.margin[axis][0].unwrap_or_default()
    }
}

impl Layouter {
    /// One step of the boxes that something holds: one is placed, and the next begun. `Run::placed` has them once all are.
    pub(crate) fn place(&mut self, run: &mut Run, contents: &Contents, mut placing: Box<Placing>) {
        if let Some(stands) = placing.now.take() {
            let id = run.done.take().expect("it was laid out");
            self.placed(&mut placing, stands, id);
        }
        let Some(waits) = placing.waits.get(placing.at).cloned() else {
            run.placed = Some(placing.placed);
            return;
        };
        let style = &contents.get(waits.loose.id).style;
        let stands = Stands::of(style, &waits);
        let mut frames = Vec::new();
        let space = self.space_away(
            &mut frames,
            contents,
            waits.loose.id,
            &stands,
            waits.around[1],
        );
        let Some(space) = space else {
            run.stack.push(Frame::Place(placing));
            run.stack.extend(frames);
            return;
        };
        placing.at += 1;
        placing.now = Some(stands);
        run.stack.push(Frame::Place(placing));
        self.lay(run, waits.loose.id, space);
    }

    fn placed(&self, placing: &mut Placing, stands: Stands, id: FragmentId) {
        let waits = placing.waits[placing.at - 1].clone();
        let fragment = self.get(id);
        let at = stands.corner(fragment.size);
        for loose in &fragment.loose {
            let way: Vec<u32> = waits.loose.way.steps().collect();
            let way = way.into_iter().rev();
            let loose = Loose {
                way: way.fold(loose.way.clone(), |way, step| way.behind(step)),
                ..loose.moved(at)
            };
            // What it does not hold is fixed or in the top layer, since it holds all else.
            debug_assert!(
                loose.is_fixed || loose.is_top,
                "a box that is out of the flow holds what is absolute in it"
            );
            match placing.fixed {
                Some((around, is_rtl)) if placing.is_window || !loose.is_top => {
                    let loose = match placing.is_window {
                        true => loose.in_window(around[1], is_rtl),
                        false => loose,
                    };
                    placing.waits.push(Waits {
                        scrolls: placing.is_window && !loose.is_fixed,
                        loose,
                        around,
                        is_rtl,
                    });
                }
                _ => placing.placed.loose.push(loose),
            }
        }
        placing.placed.away.push(Away {
            way: waits.loose.way,
            id: waits.loose.id,
            is_fixed: waits.loose.is_fixed,
            is_top: waits.loose.is_top,
            at,
            around: waits.around,
            fragment: id,
        });
    }

    /// §4.1 Automatic Sizes of Absolutely-Positioned Boxes: what it is laid out in, or none where the widths of its content are found first.
    fn space_away(
        &self,
        frames: &mut Vec<Frame>,
        contents: &Contents,
        id: BoxId,
        stands: &Stands,
        around: Point,
    ) -> Option<Space> {
        let node = contents.get(id);
        let style: &BoxStyle = &node.style;
        let mut space = Space {
            width: around[0],
            height: Some(around[1]),
            fits: true,
            is_first: false,
            is_quirky: false,
            is_rtl: false,
            beside: BesideId::NONE,
            taken: LayoutUnit::ZERO,
            above: LayoutUnit::ZERO,
            more: [LayoutUnit::ZERO; 2],
            page: None,
            clamp: None,
            given: [GivenId::default(); 2],
            is_item: false,
            justify: None,
            sets: [Set::Own; 2],
        };
        let edges = edges(style, [around[0]; 2]);
        let sums = [edges[LEFT] + edges[RIGHT], edges[TOP] + edges[BOTTOM]];
        let room =
            [0, 1].map(|axis: usize| (stands.room(axis) - stands.margins(axis)).max(sums[axis]));
        // Between two insets one goes as far as they let it: by itself where nothing is said, and where that is, by `stretch`.
        let is_normal = |axis: usize| {
            let align = [style.item.justify, style.item.align][axis];
            matches!(align, None | Some((Align::Normal, _)))
        };
        let is_stretched = |axis: usize| {
            let align = [style.item.justify, style.item.align][axis];
            let is_open = style.size[axis] == Size::Auto && stands.is_between[axis];
            is_open && matches!(align, Some((Align::Stretch, _)))
        };
        if let Content::Replaced(natural, _) = &node.content {
            let mut own = BoxStyle::clone(style);
            for axis in 0..2 {
                if is_stretched(axis) {
                    let less = if style.by_border {
                        LayoutUnit::ZERO
                    } else {
                        sums[axis]
                    };
                    own.size[axis] = Size::Of(Length::Of(room[axis] - less));
                }
            }
            let size = replaced_size(&own, *natural, (space, Some(space.width)), &edges);
            space.sets = size.map(Set::To);
            return Some(space);
        }
        let height = |size: &Size| match size {
            Size::Stretch => Some(room[1]),
            size => said_height(style, size, space, &edges),
        };
        let within = |of: LayoutUnit| {
            let most = height(&style.most[1]).unwrap_or(LayoutUnit::MAX);
            of.min(most).max(height(&style.least[1]).unwrap_or(sums[1]))
        };
        let is_wide = style.size[0] == Size::Auto;
        // A table is as large as what is in it, as in Chrome 159.
        let is_table = matches!(node.content, Content::Table(_));
        let is_open = |axis: usize| {
            let is_open = style.size[axis] == Size::Auto && stands.is_between[axis];
            is_open && is_normal(axis) && !is_table
        };
        // With a ratio one side goes by the other where that is known: §4.1, "ratio-dependent axis".
        let has_ratio = style.ratio.is_some();
        let is_high = style.size[1] != Size::Auto || is_stretched(1);
        let is_across = is_stretched(0) || is_open(0) && !(has_ratio && is_high);
        let is_by_width = has_ratio && (!is_wide || is_across);
        let fills = [is_across, is_stretched(1) || is_open(1) && !is_by_width];
        let down = height(&style.size[1])
            .or(fills[1].then_some(room[1]))
            .map(within);
        if fills[1] || style.size[1] == Size::Stretch {
            space.sets[1] = Set::To(down.expect("it fills what is there"));
        }

        let is_content =
            |size: &Size| matches!(size, Size::MinContent | Size::MaxContent | Size::FitContent);
        let wide = down.filter(|_| is_wide && !fills[0]);
        let wide = wide.and_then(|down| form::by_ratio(style, &edges, 0, down));
        let holds = wide.is_some() && form::holds_content(style, 0);
        let asks = is_wide && !fills[0] && wide.is_none()
            || holds
            || [&style.size[0], &style.least[0], &style.most[0]]
                .into_iter()
                .any(is_content);
        let bar = bars(style.overflow, &style.bars, [false; 2])[0];
        let content = match asks {
            true => self.wanted_widths(frames, id)?,
            false => [LayoutUnit::ZERO; 2],
        };
        let content = content.map(|width| width + sums[0] + bar);
        let fitting = content[1].min(content[0].max(room[0]));
        let across = |size: &Size| match size {
            Size::Auto => None,
            Size::MinContent => Some(content[0]),
            Size::MaxContent => Some(content[1]),
            Size::FitContent => Some(fitting),
            Size::Stretch => Some(room[0]),
            Size::Of(length) => Some(bordered(style, length.get(around[0]), sums[0])),
        };
        let width = across(&style.size[0]).or(wide);
        let width = width.unwrap_or(if fills[0] { room[0] } else { fitting });
        let further = match is_wide && wide.is_none() {
            true => form::widths(style, &edges, space),
            false => [holds.then_some(content[0]), None],
        };
        let ends = [&style.least[0], &style.most[0]].map(across);
        space.sets[0] = Set::To(form::within(width, ends, further).max(sums[0]));
        Some(space)
    }
}
