//! css-position-3 §4 Absolute Positioning Layout Model: the size and the place of a box that is out of the flow, in what holds it.
//!
//! The fragment of the box that it stands in says where it would stand, and that goes up from fragment to fragment to the one that is
//! its containing block, which lays it out once its own size is known. So a fragment names no box around it, and one that is found
//! again holds wherever it is.
//!
//! Residual. Not covered: `align-self` and `justify-self` of a box between two insets, which Chrome 159 goes by; and one whose containing
//! block is given by an anchor. The next diff builds: the alignment of css-align-3 in what the insets leave. Absence shows as: a panel
//! with `inset: 0; place-self: center` that fills the window.

use crate::floats::BesideId;
use crate::flow::{
    Frame, Layouter, Run, Set, Space, bars, bordered, edges, replaced_size, said_height,
};
use crate::form;
use crate::fragment::{Away, Edge, FragmentId, Loose, Point};
use crate::place::Area;
use crate::store::{BoxId, Contents};
use crate::style::{BOTTOM, BoxStyle, LEFT, RIGHT, Size, TOP};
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
    /// The corner and the size of its containing block without what its insets take.
    from: Point,
    room: Point,
    margin: [[Option<LayoutUnit>; 2]; 2],
    ends: [Edge; 2],
    /// Neither inset is `auto`.
    is_between: [bool; 2],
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
        let mut stands = Stands {
            from: corner,
            room: size,
            margin: [0, 1].map(|axis: usize| {
                [STARTS[axis], ENDS[axis]].map(|side| {
                    let margin = style.margin[side].as_ref();
                    margin.map(|margin| margin.get(size[0]))
                })
            }),
            ends: [Edge::Start; 2],
            is_between: [false; 2],
        };
        for axis in 0..2 {
            let inset = |side: usize| {
                style.inset[side]
                    .as_ref()
                    .map(|inset| inset.get(size[axis]))
            };
            let zero = LayoutUnit::ZERO;
            let is_low = axis == 0 && waits.is_rtl;
            // Where its edges would be from those of the containing block.
            let near = stand.at[axis] - corner[axis];
            let far = size[axis] - near - stand.size[axis];
            let (start, end, edge) = match (inset(STARTS[axis]), inset(ENDS[axis])) {
                (None, None) => match stand.ends[axis] {
                    Edge::Start => (near, zero, Edge::Start),
                    Edge::End => (zero, far, Edge::End),
                    Edge::Center => {
                        let near = near + stand.size[axis].half();
                        let far = size[axis] - near;
                        let twice = |of: LayoutUnit| size[axis] - (of + of);
                        match near <= far {
                            true => (zero, twice(near), Edge::Center),
                            false => (twice(far), zero, Edge::Center),
                        }
                    }
                },
                (Some(start), None) => (start, zero, Edge::Start),
                (None, Some(end)) => (zero, end, Edge::End),
                (Some(start), Some(end)) => {
                    stands.is_between[axis] = true;
                    (start, end, if is_low { Edge::End } else { Edge::Start })
                }
            };
            let room = size[axis] - start - end;
            // The weaker one gives way where nothing is left between them.
            stands.from[axis] = corner[axis]
                + match edge {
                    Edge::End if room < zero => start + room,
                    _ => start,
                };
            stands.room[axis] = room.or_zero();
            stands.ends[axis] = edge;
        }
        stands
    }

    fn margins(&self, axis: usize) -> LayoutUnit {
        let [start, end] = self.margin[axis];
        start.unwrap_or_default() + end.unwrap_or_default()
    }

    /// §4.2 Auto Margins and §4.3 Self-Alignment: the corner of the box once its size is known.
    fn corner(&self, size: Point, is_rtl: bool) -> Point {
        [0, 1].map(|axis: usize| {
            let rest = self.room[axis] - size[axis] - self.margins(axis);
            let [start, end] = self.margin[axis];
            let far = |end: LayoutUnit| self.from[axis] + self.room[axis] - end - size[axis];
            if self.is_between[axis] {
                match (start, end) {
                    (None, None) if axis == 0 && rest < LayoutUnit::ZERO => {
                        return match is_rtl {
                            true => far(LayoutUnit::ZERO),
                            false => self.from[axis],
                        };
                    }
                    (None, None) => return self.from[axis] + rest.half(),
                    (None, Some(_)) => return self.from[axis] + rest,
                    (Some(start), None) => return self.from[axis] + start,
                    _ => {}
                }
            }
            let (start, end) = (start.unwrap_or_default(), end.unwrap_or_default());
            match self.ends[axis] {
                Edge::Start => self.from[axis] + start,
                Edge::End => far(end),
                Edge::Center => self.from[axis] + start + rest.half(),
            }
        })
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
        let at = stands.corner(fragment.size, waits.is_rtl);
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
            is_item: false,
            justify: None,
            sets: [Set::Own; 2],
        };
        let edges = edges(style, [around[0]; 2]);
        let sums = [edges[LEFT] + edges[RIGHT], edges[TOP] + edges[BOTTOM]];
        let room =
            [0, 1].map(|axis: usize| (stands.room[axis] - stands.margins(axis)).max(sums[axis]));
        if let Content::Replaced(natural, _) = &node.content {
            let size = replaced_size(style, *natural, space, &edges);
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
        let is_open =
            |axis: usize| style.size[axis] == Size::Auto && stands.is_between[axis] && !is_table;
        // With a ratio the height goes by a width that is known: §4.1, "ratio-dependent axis".
        let is_by_width = style.ratio.is_some() && (!is_wide || stands.is_between[0]);
        let fills = [is_open(0), is_open(1) && !is_by_width];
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
        let bar = bars(style.overflow, style.bar, [false; 2])[0];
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
