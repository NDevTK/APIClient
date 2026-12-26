//! CSS 2 §9.4.1 Block formatting contexts and §10 Visual formatting model details: the fragment of a box in a space. A box that is laid
//! out within another is a frame of `Layouter::stack`, so no page decides how deep this program goes, and it rests between two frames.
//!
//! Residual. Not covered: floats, which stand where they would without; tables, whose children are blocks; vertical writing;
//! form controls; and a root that is out of the flow. The next diffs build: the floats that reach a box, as a part of its space, and
//! each of the others. Absence shows as: a page whose columns stand one below the other.

use crate::away::{Placed, Placing, Waits};
use crate::fields::Field;
use crate::form;
use crate::fragment::{Away, Fragment, FragmentId, Line, Loose, Parts, Piece, Point, Shows, Strut};
use crate::grid::{self, Drawn};
use crate::lines::{Boxed, Breaker, Faces, Measured, aligned, intrinsic, line_height};
use crate::place::Area;
use crate::store::{BoxId, Contents, One};
use crate::style::{
    BOTTOM, BoxStyle, Holds, Inner, LEFT, Length, Overflow, Position, RIGHT, Sides, Size, TOP,
    TextStyle,
};
use crate::tree::{Content, Inline, Item, Natural};
use crate::unit::LayoutUnit;
use renderer_base::Work;
use renderer_base::hash::Seeded;
use std::collections::HashMap;
use std::sync::Arc;
use std::task::Poll;

/// What the container of an item decides of its size along an axis.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Set {
    /// Nothing: its style does.
    Own,
    /// It is as large as its content, whatever its style says.
    Content,
    /// So large is its border box.
    To(LayoutUnit),
    /// The same, where a percentage in it is of no known length.
    Loose(LayoutUnit),
}

/// What a box is laid out in.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Space {
    /// How wide it is, for the box with its margins.
    pub width: LayoutUnit,
    /// How high it is, where that is known before its content is: percentages of heights are of it.
    pub height: Option<LayoutUnit>,
    /// CSS 2 §10.3.5 Shrink-to-fit: the box is as wide as what is in it, where that is less.
    pub fits: bool,
    /// It is the root's: margins of what is in it stay there.
    pub is_first: bool,
    /// Quirks Mode §3.5 "The percentage height calculation quirk": boxes in one whose height is not said go by the height around it.
    pub is_quirky: bool,
    /// It is an item of a flex or grid container, which decides its size across and down.
    pub is_item: bool,
    pub sets: [Set; 2],
}

impl Space {
    /// One of a width and of no known height, for a box that is as wide as its content.
    pub(crate) fn open(width: LayoutUnit) -> Space {
        Space {
            width,
            height: None,
            fits: true,
            is_first: false,
            is_quirky: false,
            is_item: false,
            sets: [Set::Own; 2],
        }
    }
}

/// Lays boxes out. What it found holds for any box that is the same one, in any tree.
#[derive(Default)]
pub struct Layouter {
    fragments: Vec<Arc<Fragment>>,
    numbers: HashMap<(BoxId, Space), FragmentId, Seeded>,
    /// css-sizing-3 §4: how wide the content is with every line cut where it may be, and with none.
    widths: HashMap<BoxId, Point, Seeded>,
}

/// One document's way through a `Layouter`, which others may use while it rests.
pub struct Run {
    pub(crate) stack: Vec<Frame>,
    /// The fragment that was finished last.
    pub(crate) done: Option<FragmentId>,
    /// The boxes that were placed last in what holds them.
    pub(crate) placed: Option<Placed>,
    /// The root's fragment, and the boxes that the window holds.
    laid: Option<FragmentId>,
    pub away: Vec<Away>,
    /// How far right and down those go that are not fixed.
    reach: Point,
    window: Window,
    root: BoxId,
    /// The document goes over the window's right or its lower edge. A scroll bar that came for it stays.
    is_over: [bool; 2],
}

/// What the page is seen through.
#[derive(Clone, Copy, Debug)]
pub struct Window {
    pub size: Point,
    pub overflow: [Overflow; 2],
    pub bar: LayoutUnit,
    /// The document is in quirks mode.
    pub is_quirky: bool,
}

impl Default for Window {
    fn default() -> Window {
        Window {
            size: [LayoutUnit::ZERO; 2],
            overflow: [Overflow::Visible; 2],
            bar: LayoutUnit::whole(15),
            is_quirky: false,
        }
    }
}

pub(crate) enum Frame {
    Layout(Box<Layout>),
    Measure(Measure),
    Place(Box<Placing>),
}

impl Frame {
    pub(crate) fn layout(id: BoxId, space: Space) -> Frame {
        Frame::Layout(Box::new(Layout {
            id,
            space,
            is_over: [false; 2],
            state: None,
            fragment: None,
        }))
    }

    fn measure(id: BoxId) -> Frame {
        Frame::Measure(Measure {
            id,
            at: 0,
            found: [LayoutUnit::ZERO; 2],
            boxes: Vec::new(),
        })
    }
}

pub(crate) struct Layout {
    id: BoxId,
    space: Space,
    /// Its content went over its right or its lower edge, so it has the scroll bar for that: css-overflow-3 §3.2.
    is_over: [bool; 2],
    state: Option<State>,
    /// It is finished but for the boxes that it holds, which are placed.
    fragment: Option<Fragment>,
}

/// A box whose width is known.
pub(crate) struct State {
    /// What its style says where its container leaves that to it.
    pub(crate) style: Arc<BoxStyle>,
    /// That of its border box.
    width: LayoutUnit,
    /// Its borders and paddings.
    pub(crate) edges: Sides<LayoutUnit>,
    /// What its children are laid out in.
    pub(crate) inner: Space,
    /// How many children or items are done.
    at: usize,
    /// How far down the children go, the margins of the last one that are still open, and those that go out above.
    down: LayoutUnit,
    open: Strut,
    before: Strut,
    /// Nothing of the box stands above its children's margins that they do not collapse with.
    is_through: bool,
    pub(crate) kids: Vec<(Point, Option<FragmentId>)>,
    /// What is in them and out of the flow, and which of those an inline box in the lines holds.
    pub(crate) loose: Vec<Loose>,
    held: Vec<Waits>,
    /// How far right and down they go.
    pub(crate) reach: Point,
    /// Those of items of lines.
    boxes: Vec<Option<Boxed>>,
    pub(crate) baselines: [Option<LayoutUnit>; 2],
    /// As in its fragment.
    pub(crate) bars: Point,
    /// How far right the margins of what is in its flow go, and how far down where that is not where its content ends.
    pub(crate) across: LayoutUnit,
    pub(crate) end: Option<LayoutUnit>,
    /// The tracks of a grid.
    pub(crate) drawn: Option<Arc<Drawn>>,
    /// What is a share of its height is one of the height around it.
    passes: bool,
}

pub(crate) struct Measure {
    id: BoxId,
    at: usize,
    found: Point,
    boxes: Vec<Option<Point>>,
}

fn margin(style: &BoxStyle, side: usize, whole: LayoutUnit) -> LayoutUnit {
    let margin = style.margin[side].as_ref();
    margin.map_or(LayoutUnit::ZERO, |margin| margin.get(whole))
}

/// The paddings, whose percentages are of the width around.
fn padding(style: &BoxStyle, whole: LayoutUnit) -> Sides<LayoutUnit> {
    [TOP, RIGHT, BOTTOM, LEFT].map(|side| style.padding[side].get(whole).or_zero())
}

/// Borders and paddings.
pub(crate) fn edges(style: &BoxStyle, whole: LayoutUnit) -> Sides<LayoutUnit> {
    let padding = padding(style, whole);
    [TOP, RIGHT, BOTTOM, LEFT].map(|side| style.border[side] + padding[side])
}

/// Whether the box begins a formatting context of its own, which no margin goes out of: CSS 2 §9.4.1.
fn is_context(style: &BoxStyle) -> bool {
    style.inner != Inner::Flow
        || style.scrolls()
        || style.is_floating()
        || style.is_out_of_flow()
        || style.outer == crate::style::Outer::Inline
}

/// Whether no margin of what is in the box goes out of it.
fn is_shut(style: &BoxStyle, space: Space) -> bool {
    is_context(style) || space.is_first || space.is_item
}

/// The style as the container of an item leaves it: a size that is set is the one it says, with no least and no greatest.
fn left(style: &One<BoxStyle>, space: Space) -> Arc<BoxStyle> {
    if space.sets == [Set::Own; 2] {
        return style.share();
    }
    let mut own = BoxStyle::clone(style);
    let edges = edges(style, space.width);
    let around = [edges[LEFT] + edges[RIGHT], edges[TOP] + edges[BOTTOM]];
    for (axis, set) in space.sets.into_iter().enumerate() {
        own.size[axis] = match set {
            Set::Own => continue,
            Set::Content => Size::Auto,
            Set::To(size) | Set::Loose(size) => {
                let inner = (size - around[axis]).or_zero();
                Size::Of(Length::Of(if style.by_border { size } else { inner }))
            }
        };
        (own.least[axis], own.most[axis]) = (Size::Auto, Size::Auto);
    }
    Arc::new(own)
}

/// A width or a height that is said, as that of the border box: `box-sizing` decides whether it holds the edges.
pub(crate) fn bordered(style: &BoxStyle, length: LayoutUnit, edges: LayoutUnit) -> LayoutUnit {
    match style.by_border {
        true => length.max(edges),
        false => length.or_zero() + edges,
    }
}

impl Run {
    /// Begins with the root's box in the window: css-position-3 §2.1 "initial containing block".
    pub fn new(root: BoxId, window: Window) -> Run {
        Run {
            stack: Vec::new(),
            done: None,
            placed: None,
            laid: None,
            away: Vec::new(),
            reach: [LayoutUnit::ZERO; 2],
            window,
            root,
            is_over: [false; 2],
        }
    }

    /// The width of the window's scroll bar at its right, and the height of that below.
    pub fn bars(&self) -> Point {
        // css-overflow-3 §3.3: what neither the root nor its body says is `auto` for the window.
        let overflow = self.window.overflow.map(|of| match of {
            Overflow::Visible => Overflow::Auto,
            of => of,
        });
        bars(overflow, self.window.bar, self.is_over)
    }

    /// The window without its scroll bars.
    pub fn room(&self) -> Point {
        let bars = self.bars();
        [0, 1].map(|axis: usize| self.window.size[axis] - bars[axis])
    }

    /// The root's fragment, once it is laid out.
    pub fn fragment(&self) -> FragmentId {
        self.laid.expect("it ran to its end")
    }

    /// Where the corner of the root's border box is: its margins keep it off the window's edge.
    pub fn corner(&self, contents: &Contents, root: &Fragment) -> Point {
        let style = &contents.get(self.root).style;
        let left = left_of(style, root.size[0], self.room()[0]);
        [left, root.before.sum()]
    }

    /// cssom-view-1 §2 "scrolling area" of the window.
    pub fn area(&self, contents: &Contents, root: &Fragment) -> Point {
        let (corner, room) = (self.corner(contents, root), self.room());
        let own = [LayoutUnit::ZERO, root.behind.sum()];
        [0, 1].map(|axis: usize| {
            let end = corner[axis] + (root.size[axis] + own[axis]).max(root.reach[axis]);
            end.max(room[axis]).max(self.reach[axis])
        })
    }

    fn space(&self) -> Space {
        Space {
            width: self.room()[0],
            height: Some(self.room()[1]),
            fits: false,
            is_first: true,
            is_quirky: self.window.is_quirky,
            is_item: false,
            sets: [Set::Own; 2],
        }
    }
}

impl Layouter {
    /// Goes on. Ready with the root's fragment.
    pub fn step(
        &mut self,
        run: &mut Run,
        contents: &Contents,
        faces: &mut dyn Faces,
        work: &mut Work,
    ) -> Poll<FragmentId> {
        loop {
            let Some(frame) = run.stack.pop() else {
                if let Some(id) = run.done.take() {
                    run.laid = Some(id);
                    self.place_in_window(run, contents, id);
                    continue;
                }
                let Some(id) = run.laid else {
                    self.lay(run, run.root, run.space());
                    continue;
                };
                if let Some(placed) = run.placed.take() {
                    self.placed_in_window(run, placed);
                }
                let (area, room) = (run.area(contents, self.get(id)), run.room());
                let bars = run.bars();
                run.is_over =
                    [0, 1].map(|axis: usize| run.is_over[axis] || area[axis] > room[axis]);
                if bars == run.bars() {
                    return Poll::Ready(id);
                }
                run.laid = None;
                continue;
            };
            if work.is_done() {
                run.stack.push(frame);
                return Poll::Pending;
            }
            work.charge(1);
            match frame {
                Frame::Layout(layout) => self.layout(run, contents, layout, faces),
                Frame::Measure(measure) => self.measure(run, contents, measure, faces),
                Frame::Place(placing) => self.place(run, contents, placing),
            }
        }
    }

    /// css-position-3 §2.1: the window holds what nothing else does.
    fn place_in_window(&self, run: &mut Run, contents: &Contents, id: FragmentId) {
        let root = self.get(id);
        let corner = run.corner(contents, root);
        let around = [Point::default(), run.room()];
        let is_rtl = contents.get(run.root).text.is_rtl;
        let waits = root.loose.iter().map(|loose| Waits {
            loose: loose.moved(corner),
            around,
            is_rtl,
        });
        let placing = Placing::new(waits.collect(), Some((around, is_rtl)));
        run.stack.push(Frame::Place(Box::new(placing)));
    }

    fn placed_in_window(&self, run: &mut Run, placed: Placed) {
        debug_assert!(placed.loose.is_empty(), "the window holds all");
        let flowing = placed.away.iter().filter(|away| !away.is_fixed);
        run.reach = flowing.fold(Point::default(), |was, away| {
            let fragment = self.get(away.fragment);
            reach(was, away.at, fragment.size, fragment.reach)
        });
        run.away = placed.away;
    }

    pub fn is_empty(&self) -> bool {
        self.fragments.is_empty()
    }

    /// How many fragments it found.
    pub fn len(&self) -> usize {
        self.fragments.len()
    }

    pub fn get(&self, id: FragmentId) -> &Arc<Fragment> {
        &self.fragments[id.0 as usize]
    }

    pub(crate) fn lay(&mut self, run: &mut Run, id: BoxId, space: Space) {
        run.done = self.known(id, space);
        if run.done.is_none() {
            run.stack.push(Frame::layout(id, space));
        }
    }

    /// The fragment of a box in a space, if it was found. One that asks no height holds in a space of any.
    pub(crate) fn known(&self, id: BoxId, space: Space) -> Option<FragmentId> {
        let any = Space {
            height: None,
            ..space
        };
        let any = self.numbers.get(&(id, any)).copied();
        let any = any.filter(|id| space.height.is_none() || !self.get(*id).asks_height);
        any.or_else(|| self.numbers.get(&(id, space)).copied())
    }

    /// The widths of what is in the box, or none and a frame that finds them.
    pub(crate) fn wanted_widths(&self, waits: &mut Vec<Frame>, id: BoxId) -> Option<Point> {
        let known = self.widths.get(&id).copied();
        if known.is_none() {
            waits.push(Frame::measure(id));
        }
        known
    }

    fn widths(&mut self, run: &mut Run, id: BoxId) -> Option<Point> {
        self.wanted_widths(&mut run.stack, id)
    }

    /// One step of a box: it is finished, or a child is begun and the box waits below it.
    fn layout(
        &mut self,
        run: &mut Run,
        contents: &Contents,
        mut layout: Box<Layout>,
        faces: &mut dyn Faces,
    ) {
        let node = contents.get(layout.id);
        if let Some(mut fragment) = layout.fragment.take() {
            let placed = run.placed.take().expect("what it holds is placed");
            for away in &placed.away {
                let kid = self.get(away.fragment);
                let further = |was: Point| reach(was, away.at, kid.size, kid.reach);
                (fragment.reach, fragment.inside) =
                    (further(fragment.reach), further(fragment.inside));
            }
            fragment.loose.extend(placed.loose);
            fragment.away = placed.away;
            self.finish(run, layout, fragment);
            return;
        }
        let Some(state) = &mut layout.state else {
            let place = run.stack.len();
            match self.begun(run, contents, layout.id, layout.space, layout.is_over) {
                Some(state) => {
                    layout.state = Some(state);
                    run.stack.push(Frame::Layout(layout));
                }
                // The frame that finds the widths runs first.
                None => run.stack.insert(place, Frame::Layout(layout)),
            }
            return;
        };
        let mut fragment = match &node.content {
            Content::Replaced(natural) => replaced(*natural, layout.space, state),
            Content::Flex(kids) | Content::Grid(kids) => {
                let (space, is_rtl) = (layout.space, node.text.is_rtl);
                let found = match node.style.grid {
                    Some(_) => self.grid(contents, state, space, kids, is_rtl),
                    None => self.flex(contents, state, space, kids, is_rtl),
                };
                match found {
                    Ok(content) => state.finish(layout.space, content, None),
                    Err(waits) => {
                        run.stack.push(Frame::Layout(layout));
                        run.stack.extend(waits);
                        return;
                    }
                }
            }
            Content::Blocks(kids) => {
                if state.kids.len() < state.at
                    && let Some(done) = run.done.take()
                {
                    let style = &contents.get(kids[state.at - 1]).style;
                    state.place(style, done, &self.fragments[done.0 as usize]);
                }
                while let Some(kid) = kids.get(state.at) {
                    let style = &contents.get(*kid).style;
                    state.at += 1;
                    if style.is_out_of_flow() {
                        state.leave(style, *kid, &node.text);
                        continue;
                    }
                    let space = Space {
                        fits: style.is_floating(),
                        ..state.inner
                    };
                    run.stack.push(Frame::Layout(layout));
                    run.done = None;
                    self.lay(run, *kid, space);
                    return;
                }
                if let Some(field) = &node.field {
                    let rows = field.rows.map(|rows| {
                        let line = line_height(faces.metrics(&node.text), &node.text);
                        line.times(rows as f32)
                    });
                    state.settle(field, layout.space, rows);
                }
                let content = state.down;
                state.finish(layout.space, content, None)
            }
            Content::Lines(inline) => {
                if state.boxes.len() < state.at
                    && let Some(id) = run.done.take()
                {
                    let (Item::Atomic(kid) | Item::Aside(kid) | Item::Block(kid)) =
                        &inline.items[state.at - 1]
                    else {
                        unreachable!("only a box is laid out");
                    };
                    state.boxes.push(Some(Boxed {
                        style: contents.get(*kid).style.clone(),
                        id,
                        fragment: self.get(id).clone(),
                    }));
                }
                while let Some(item) = inline.items.get(state.at) {
                    state.at += 1;
                    let (kid, fits) = match item {
                        Item::Aside(kid) if contents.get(*kid).style.is_out_of_flow() => {
                            state.boxes.push(None);
                            continue;
                        }
                        Item::Atomic(kid) | Item::Aside(kid) => (kid, true),
                        Item::Block(kid) => (kid, false),
                        _ => {
                            state.boxes.push(None);
                            continue;
                        }
                    };
                    let space = Space {
                        fits,
                        ..state.inner
                    };
                    run.stack.push(Frame::Layout(layout));
                    run.done = None;
                    self.lay(run, *kid, space);
                    return;
                }
                let measured = Measured::new(inline, faces);
                let breaker = Breaker {
                    inline,
                    measured: &measured,
                    style: &node.text,
                    width: state.inner.width,
                    boxes: &state.boxes,
                };
                let mut broken = breaker.lines(faces);
                let mut corner = [state.edges[LEFT], state.edges[TOP]];
                if node.field.as_ref().is_some_and(|field| field.is_middle) {
                    let around = state.edges[TOP] + state.edges[BOTTOM] + state.bars[1];
                    let height = state.outer_height(layout.space, broken.height + around) - around;
                    corner[1] += (height - broken.height).or_zero().half();
                }
                for line in &mut broken.lines {
                    line.top += corner[1];
                    line.baseline += corner[1];
                    for piece in &mut line.pieces {
                        piece.at[0] += corner[0];
                        piece.at[1] += corner[1];
                    }
                }
                for piece in broken.lines.iter().flat_map(|line| &line.pieces) {
                    let kid = state.boxes[piece.item as usize].as_ref();
                    let kid = kid.filter(|_| matches!(piece.shows, Shows::Box(_)));
                    let further = kid.map_or([LayoutUnit::ZERO; 2], |kid| kid.fragment.reach);
                    // The margins of a box in a line are in the line.
                    let margins = kid.map_or([LayoutUnit::ZERO; 2], |kid| {
                        [RIGHT, BOTTOM].map(|side| margin(&kid.style, side, state.inner.width))
                    });
                    let size = [0, 1].map(|axis: usize| piece.size[axis] + margins[axis]);
                    state.across = state.across.max(piece.at[0] + size[0]);
                    state.reach = reach(state.reach, piece.at, size, further);
                }
                state.leave_lines(contents, inline, &node.text, &broken.lines);
                let filled = broken.lines.iter().filter(|line| !line.height.is_zero());
                let baselines: Vec<LayoutUnit> = filled.map(|line| line.baseline).collect();
                state.baselines = [baselines.first().copied(), baselines.last().copied()];
                if !broken.height.is_zero() {
                    state.is_through = false;
                }
                state.finish(layout.space, broken.height, Some(broken.lines))
            }
        };
        let style = state.style.clone();
        fragment.asks_height = style.asks_height();
        let asks = |id: &FragmentId| self.get(*id).asks_height;
        let is_asked = match (&node.content, &fragment.parts) {
            (Content::Flex(kids) | Content::Grid(kids), Parts::Blocks(found)) => {
                let is_one = |id: &BoxId| contents.get(*id).style.asks_height();
                kids.iter().any(is_one) || found.iter().filter_map(|(_, id)| id.as_ref()).any(asks)
            }
            (_, Parts::Blocks(found)) => found.iter().filter_map(|(_, id)| id.as_ref()).any(asks),
            _ => state
                .boxes
                .iter()
                .flatten()
                .any(|kid| kid.fragment.asks_height),
        };
        match state.passes {
            true => fragment.asks_height |= is_asked,
            false => fragment.is_asked = is_asked,
        }
        let start = [LEFT, TOP].map(|side| style.border[side]);
        let end = [RIGHT, BOTTOM].map(|side| style.border[side]);
        let room =
            |axis: usize| fragment.size[axis] - start[axis] - end[axis] - fragment.bars[axis];
        let around = [start, [room(0), room(1)].map(LayoutUnit::or_zero)];
        let is_rtl = node.text.is_rtl;
        let mut waits = std::mem::take(&mut state.held);
        let content = {
            let corner = [state.edges[LEFT], state.edges[TOP]];
            let height = fragment.size[1] - state.edges[TOP] - state.edges[BOTTOM];
            [corner, [state.inner.width, height - fragment.bars[1]]]
        };
        for mut loose in std::mem::take(&mut state.loose) {
            // What a grid holds stands between its lines.
            let lines = &contents.get(loose.id).style.item.lines;
            let own = match (&style.grid, &fragment.drawn, lines) {
                (Some(own), Some(drawn), Some(lines)) => {
                    grid::around(own, drawn, lines, around, content, is_rtl)
                }
                _ => around,
            };
            match style.holds.takes(&loose) {
                true => {
                    if style.grid.is_some() && loose.way.steps().nth(1).is_none() {
                        [loose.stand.at, loose.stand.size] = own;
                    }
                    waits.push(Waits {
                        loose,
                        around: own,
                        is_rtl,
                    });
                }
                false => fragment.loose.push(loose),
            }
        }
        if waits.is_empty() {
            self.finish(run, layout, fragment);
            return;
        }
        let fixed = (style.holds == Holds::All).then_some((around, is_rtl));
        layout.fragment = Some(fragment);
        run.stack.push(Frame::Layout(layout));
        run.stack
            .push(Frame::Place(Box::new(Placing::new(waits, fixed))));
    }

    /// A box is done, unless what is in it goes over an edge that has a scroll bar then.
    fn finish(&mut self, run: &mut Run, mut layout: Box<Layout>, mut fragment: Fragment) {
        let state = layout.state.as_ref().expect("it was laid out");
        let style = state.style.clone();
        if style.scrolls() {
            let borders = [style.border[RIGHT], style.border[BOTTOM]];
            let end =
                [0, 1].map(|axis: usize| fragment.size[axis] - borders[axis] - fragment.bars[axis]);
            let is_over = [0, 1].map(|axis: usize| {
                let is_new = fragment.inside[axis] > end[axis];
                layout.is_over[axis] || style.overflow[axis] == Overflow::Auto && is_new
            });
            if is_over != layout.is_over {
                (layout.is_over, layout.state) = (is_over, None);
                run.stack.push(Frame::Layout(layout));
                return;
            }
        }
        // What a box scrolls or cuts off goes no further for those around it.
        for axis in 0..2 {
            if style.overflow[axis] != Overflow::Visible {
                fragment.reach[axis] = LayoutUnit::ZERO;
            }
        }
        let id = FragmentId(self.fragments.len() as u32);
        self.fragments.push(Arc::new(fragment));
        let space = Space {
            height: layout.space.height.filter(|_| self.get(id).asks_height),
            ..layout.space
        };
        self.numbers.insert((layout.id, space), id);
        run.done = Some(id);
    }

    /// The state of a box before its first child, or none where its width goes by its content's, which is found first.
    fn begun(
        &mut self,
        run: &mut Run,
        contents: &Contents,
        id: BoxId,
        space: Space,
        is_over: [bool; 2],
    ) -> Option<State> {
        let node = contents.get(id);
        let style = left(&node.style, space);
        let own = &style;
        let style: &BoxStyle = &style;
        let edges = edges(style, space.width);
        let bars = bars(style.overflow, style.bar, is_over);
        let across = edges[LEFT] + edges[RIGHT];
        let margins = margin(style, LEFT, space.width) + margin(style, RIGHT, space.width);
        let rest = (space.width - margins).max(across);
        let is_content =
            |size: &Size| matches!(size, Size::MinContent | Size::MaxContent | Size::FitContent);
        let is_replaced = matches!(node.content, Content::Replaced(_));
        let is_loose = matches!(space.sets[1], Set::Loose(_));
        let is_open = !matches!(style.size[0], Size::Of(_) | Size::Stretch) && !is_replaced;
        let height = height_of(style, space, &edges).filter(|_| !is_loose);
        let by_ratio = height
            .filter(|_| is_open)
            .and_then(|height| form::by_ratio(style, &edges, 0, height));
        let holds = by_ratio.is_some() && form::holds_content(style, 0);
        // A field is as wide as it is by itself, be it a block or not.
        let fits = space.fits || node.field.is_some();
        let asks = fits && by_ratio.is_none() && style.size[0] == Size::Auto
            || holds
            || [&style.size[0], &style.least[0], &style.most[0]]
                .into_iter()
                .any(is_content);
        let content = match asks && !is_replaced {
            true => self.widths(run, id)?,
            false => [LayoutUnit::ZERO; 2],
        };
        let content = content.map(|width| width + across + bars[0]);
        let fitting = content[1].min(content[0].max(rest));
        let of = |size: &Size| match size {
            Size::Auto => None,
            Size::MinContent => Some(content[0]),
            Size::MaxContent => Some(content[1]),
            Size::FitContent => Some(fitting),
            Size::Stretch => Some(rest),
            Size::Of(length) => Some(bordered(style, length.get(space.width), across)),
        };
        let width = by_ratio.or(of(&style.size[0]));
        let width = width.unwrap_or(if fits { fitting } else { rest });
        let further = match is_open && by_ratio.is_none() {
            true => form::widths(style, &edges, space),
            false => [holds.then_some(content[0]), None],
        };
        let ends = [&style.least[0], &style.most[0]].map(of);
        let width = form::within(width, ends, further).max(across);
        let is_shut = is_shut(style, space);
        let before = margin(style, TOP, space.width);
        let is_said = matches!(style.size[1], Size::Of(_));
        let passes = !is_said
            && (style.is_anonymous
                || space.is_quirky && !style.is_out_of_flow() && style.inner == Inner::Flow);
        Some(State {
            style: own.clone(),
            width,
            edges,
            inner: Space {
                width: (width - across - bars[0]).or_zero(),
                height: height
                    .or_else(|| form::by_ratio(style, &edges, 1, width).filter(|_| !is_replaced))
                    .or_else(|| filling(style, space))
                    .map(|height| (height - edges[TOP] - edges[BOTTOM] - bars[1]).or_zero())
                    .or(space.height.filter(|_| passes)),
                fits: false,
                is_first: false,
                is_quirky: space.is_quirky,
                is_item: false,
                sets: [Set::Own; 2],
            },
            at: 0,
            down: edges[TOP],
            open: Strut::default(),
            before: Strut::of(before),
            is_through: !is_shut && edges[TOP].is_zero(),
            kids: Vec::new(),
            loose: Vec::new(),
            held: Vec::new(),
            reach: [LayoutUnit::ZERO; 2],
            boxes: Vec::new(),
            baselines: [None; 2],
            bars,
            across: LayoutUnit::ZERO,
            end: None,
            drawn: None,
            passes,
        })
    }

    /// One step of finding the widths of what is in a box.
    fn measure(
        &mut self,
        run: &mut Run,
        contents: &Contents,
        mut measure: Measure,
        faces: &mut dyn Faces,
    ) {
        let node = contents.get(measure.id);
        if let Some(Field {
            columns: Some(columns),
            ..
        }) = node.field
        {
            // Chrome 159 adds what the widest character has beyond the others, and room for the scroll bar that may come.
            let own = faces.metrics(&node.text);
            let more = if own.average > 0.0 {
                own.span - own.average
            } else {
                0.0
            };
            let width = LayoutUnit::of((own.average * columns as f32).ceil() + more);
            let scrolls = matches!(node.style.overflow[1], Overflow::Auto | Overflow::Scroll);
            let bar = if scrolls {
                node.style.bar
            } else {
                LayoutUnit::ZERO
            };
            self.widths.insert(measure.id, [width + bar; 2]);
            return;
        }
        let widest = node.field.as_ref().and_then(|field| field.widest);
        match &node.content {
            Content::Replaced(natural) => {
                let width = natural.size[0].unwrap_or(LayoutUnit::whole(300));
                measure.found = [width; 2];
            }
            Content::Flex(kids) | Content::Grid(kids) => {
                let found = match node.style.grid {
                    Some(_) => self.grid_widths(contents, measure.id, kids),
                    None => self.flex_widths(contents, measure.id, kids),
                };
                match found {
                    Ok(found) => measure.found = found,
                    Err(waits) => {
                        run.stack.push(Frame::Measure(measure));
                        run.stack.extend(waits);
                        return;
                    }
                }
            }
            Content::Blocks(kids) => {
                while let Some(kid) = widest
                    .as_ref()
                    .filter(|_| measure.at == 0)
                    .or(kids.get(measure.at))
                {
                    if !contents.get(*kid).style.is_out_of_flow() {
                        let place = run.stack.len();
                        let widths = self.contribution(&mut run.stack, contents, *kid);
                        let Some(widths) = widths else {
                            run.stack.insert(place, Frame::Measure(measure));
                            return;
                        };
                        for (found, width) in measure.found.iter_mut().zip(widths) {
                            *found = (*found).max(width);
                        }
                    }
                    measure.at += 1;
                }
            }
            Content::Lines(inline) => {
                while let Some(item) = inline.items.get(measure.at) {
                    let kid = match item {
                        Item::Atomic(kid) | Item::Block(kid) => Some(*kid),
                        _ => None,
                    };
                    let place = run.stack.len();
                    let widths = match kid {
                        Some(kid) => match self.contribution(&mut run.stack, contents, kid) {
                            Some(widths) => Some(widths),
                            None => {
                                run.stack.insert(place, Frame::Measure(measure));
                                return;
                            }
                        },
                        None => None,
                    };
                    measure.boxes.push(widths);
                    measure.at += 1;
                }
                let measured = Measured::new(inline, faces);
                measure.found = intrinsic(inline, &measured, &node.text, &measure.boxes);
            }
        }
        self.widths.insert(measure.id, measure.found);
    }

    /// css-sizing-3 §5.2: how wide a box is with its margins to one that measures what is in it, or none where that is found first.
    pub(crate) fn contribution(
        &self,
        waits: &mut Vec<Frame>,
        contents: &Contents,
        id: BoxId,
    ) -> Option<Point> {
        let node = contents.get(id);
        let style = &node.style;
        let zero = LayoutUnit::ZERO;
        let edges = edges(style, zero);
        let across = edges[LEFT] + edges[RIGHT];
        let bar = bars(style.overflow, style.bar, [false; 2])[0];
        let margins = margin(style, LEFT, zero) + margin(style, RIGHT, zero);
        let fixed = |size: &Size| match size {
            Size::Of(length) if !length.asks() => Some(bordered(style, length.get(zero), across)),
            _ => None,
        };
        let mut further = [None; 2];
        let own = match (fixed(&style.size[0]), &node.content) {
            (Some(width), _) => [width; 2],
            (None, Content::Replaced(natural)) => {
                let space = Space::open(zero);
                let [width, _] = replaced_size(style, *natural, space, &edges);
                [width; 2]
            }
            _ => {
                let space = Space::open(zero);
                let own = self
                    .wanted_widths(waits, id)?
                    .map(|width| width + across + bar);
                further = form::widths(style, &edges, space);
                let height = height_of(style, space, &edges);
                let height = height.filter(|_| matches!(style.size[0], Size::Auto | Size::Of(_)));
                match height.and_then(|height| form::by_ratio(style, &edges, 0, height)) {
                    Some(width) => {
                        let least = form::holds_content(style, 0).then_some(own[0]);
                        further = [least, None];
                        [width; 2]
                    }
                    None => own,
                }
            }
        };
        // §5.2.2 Compressible Replaced Elements: it may be as small as what its share is of.
        let is_share = |size: &Size| matches!(size, Size::Of(length) if length.asks());
        let is_share = is_share(&style.size[0]) || is_share(&style.most[0]);
        let own = match is_share && matches!(node.content, Content::Replaced(_)) {
            true => [zero, own[1]],
            false => own,
        };
        let ends = [&style.least[0], &style.most[0]].map(fixed);
        Some(own.map(|width| form::within(width, ends, further) + margins))
    }
}

/// CSS 2 §10.5: the height of the border box that the style says, if what it is a share of is known.
fn height_of(style: &BoxStyle, space: Space, edges: &Sides<LayoutUnit>) -> Option<LayoutUnit> {
    let of = |size: &Size| said_height(style, size, space, edges);
    let own = of(&style.size[1])?;
    let own = own.min(of(&style.most[1]).unwrap_or(LayoutUnit::MAX));
    Some(own.max(of(&style.least[1]).unwrap_or(LayoutUnit::ZERO)))
}

/// Quirks Mode §3.6 and §3.7: the border box of the root and of its body is at least as high as what is around it.
fn filling(style: &BoxStyle, space: Space) -> Option<LayoutUnit> {
    let around = margin(style, TOP, space.width) + margin(style, BOTTOM, space.width);
    let height = space.height.filter(|_| style.fills)?;
    Some((height - around).or_zero())
}

pub(crate) fn said_height(
    style: &BoxStyle,
    size: &Size,
    space: Space,
    edges: &Sides<LayoutUnit>,
) -> Option<LayoutUnit> {
    let length = match size {
        Size::Of(length @ Length::Of(_)) => length.get(LayoutUnit::ZERO),
        Size::Of(length) => length.get(space.height?),
        Size::Stretch => {
            let around = margin(style, TOP, space.width) + margin(style, BOTTOM, space.width);
            return Some(space.height? - around);
        }
        _ => return None,
    };
    Some(bordered(style, length, edges[TOP] + edges[BOTTOM]))
}

/// CSS 2 §10.3.2 and §10.6.2, and §10.4 for the least and the greatest: the border box of what shows something of its own.
pub(crate) fn replaced_size(
    style: &BoxStyle,
    natural: Natural,
    space: Space,
    edges: &Sides<LayoutUnit>,
) -> Point {
    let around = [edges[LEFT] + edges[RIGHT], edges[TOP] + edges[BOTTOM]];
    let inner = |size: LayoutUnit, axis: usize| (size - around[axis]).or_zero();
    let across = |size: &Size| match size {
        Size::Of(length) => Some(inner(
            bordered(style, length.get(space.width), around[0]),
            0,
        )),
        Size::Stretch => Some(inner(space.width, 0)),
        _ => None,
    };
    let down = |size: &Size| said_height(style, size, space, edges).map(|height| inner(height, 1));
    let own = natural.ratio.map(|ratio| (ratio, true));
    let ratio = match (style.ratio.or(own), natural.size) {
        (Some((ratio, false)), _) => Some(ratio.get()),
        (_, [Some(width), Some(height)]) if !width.is_zero() && !height.is_zero() => {
            Some(width.float() / height.float())
        }
        (ratio, _) => ratio.map(|(ratio, _)| ratio.get()),
    };
    // One that the style says is of the box that `box-sizing` says.
    let is_said = matches!(style.ratio, Some((_, false)));
    let edges = match is_said && style.by_border {
        true => around,
        false => [LayoutUnit::ZERO; 2],
    };
    let by_height = |height: LayoutUnit| {
        let own = (height + edges[1]).float() * ratio?;
        Some((LayoutUnit::of(own) - edges[0]).or_zero())
    };
    let by_width = |width: LayoutUnit| {
        let own = (width + edges[0]).float() / ratio?;
        Some((LayoutUnit::of(own) - edges[1]).or_zero())
    };
    let most = [across(&style.most[0]), down(&style.most[1])].map(|m| m.unwrap_or(LayoutUnit::MAX));
    let least = [across(&style.least[0]), down(&style.least[1])].map(Option::unwrap_or_default);
    let within = |size: LayoutUnit, axis: usize| size.min(most[axis]).max(least[axis]);
    let said = [across(&style.size[0]), down(&style.size[1])];
    let size = match said {
        [Some(width), Some(height)] => [within(width, 0), within(height, 1)],
        [Some(width), None] => {
            let width = within(width, 0);
            let height = by_width(width).or(natural.size[1]);
            [width, within(height.unwrap_or(LayoutUnit::whole(150)), 1)]
        }
        [None, Some(height)] => {
            let height = within(height, 1);
            let width = by_height(height).or(natural.size[0]);
            [within(width.unwrap_or(LayoutUnit::whole(300)), 0), height]
        }
        [None, None] => {
            // CSS 2 §10.3.2: one that has a form and no size is as wide as a block would be.
            let fills = natural.ratio.is_some() && natural.size == [None; 2];
            let margins = margin(style, LEFT, space.width) + margin(style, RIGHT, space.width);
            let width = match fills {
                true => (space.width - margins - around[0]).or_zero(),
                false => natural.size[0]
                    .or(natural.size[1].and_then(by_height))
                    .unwrap_or(LayoutUnit::whole(300)),
            };
            let height = natural.size[1].filter(|_| !is_said).or(by_width(width));
            let height = height.unwrap_or(LayoutUnit::whole(150));
            // The size that keeps its form as far as both ends let it.
            let mut size = [within(width, 0), height];
            if size[0] != width {
                size[1] = by_width(size[0]).unwrap_or(height);
            }
            let down = within(size[1], 1);
            if down != size[1] {
                size = [within(by_height(down).unwrap_or(size[0]), 0), down];
            }
            size
        }
    };
    [size[0] + around[0], size[1] + around[1]]
}

fn replaced(natural: Natural, space: Space, state: &State) -> Fragment {
    let style: &BoxStyle = &state.style;
    let size = replaced_size(style, natural, space, &state.edges);
    Fragment {
        size,
        parts: Parts::Blocks(Vec::new()),
        bars: [LayoutUnit::ZERO; 2],
        reach: [LayoutUnit::ZERO; 2],
        inside: [LayoutUnit::ZERO; 2],
        padding: padding(style, space.width),
        ends: [LayoutUnit::ZERO; 2],
        asks_height: false,
        is_asked: false,
        before: state.before,
        behind: Strut::of(margin(style, BOTTOM, space.width)),
        is_through: false,
        baselines: [natural.above.map(|above| size[1] - above); 2],
        loose: Vec::new(),
        away: Vec::new(),
        drawn: None,
    }
}

/// The widths and heights of scroll bars by what of the box is over its edge, across and down: that at its right scrolls down.
pub(crate) fn bars(overflow: [Overflow; 2], width: LayoutUnit, is_over: [bool; 2]) -> Point {
    [1, 0].map(|axis: usize| match overflow[axis] {
        Overflow::Scroll => width,
        Overflow::Auto if is_over[axis] => width,
        _ => LayoutUnit::ZERO,
    })
}

/// CSS 2 §10.3.3: how far a block stands from the left, where margins that are `auto` share what is left over.
pub fn left_of(style: &BoxStyle, width: LayoutUnit, whole: LayoutUnit) -> LayoutUnit {
    let rest = (whole - width).or_zero();
    match (&style.margin[LEFT], &style.margin[RIGHT]) {
        (None, None) => rest.half(),
        (None, Some(right)) => (rest - right.get(whole)).or_zero(),
        (Some(left), _) => left.get(whole),
    }
}

impl State {
    /// The text of a field stands where it does, and the field is as high as it is by itself. `rows`: how high that is, where it is not
    /// that of the text.
    fn settle(&mut self, field: &Field, space: Space, rows: Option<LayoutUnit>) {
        let own = self.down - self.edges[TOP];
        let content = rows.unwrap_or(own);
        let around = self.edges[TOP] + self.edges[BOTTOM] + self.bars[1];
        let height = self.outer_height(space, content + around) - around;
        let shift = match field.is_middle {
            true => (height - own).half(),
            false => LayoutUnit::ZERO,
        };
        for (at, _) in &mut self.kids {
            at[1] += shift;
        }
        // One without a line in it stands on the line with its content box.
        let end = field.is_middle.then_some(self.edges[TOP] + height);
        self.baselines = self.baselines.map(|of| of.map(|of| of + shift).or(end));
        self.reach[1] += shift;
        (self.down, self.end) = (self.edges[TOP] + content, Some(self.down));
        self.is_through = false;
    }

    /// Puts a child below those before it: CSS 2 §8.3.1 Collapsing margins.
    fn place(&mut self, style: &BoxStyle, id: FragmentId, kid: &Fragment) {
        let whole = self.inner.width;
        let loose = kid.loose.iter();
        if style.is_floating() {
            let left = self.edges[LEFT] + margin(style, LEFT, whole);
            let top = self.down + self.open.sum() + margin(style, TOP, whole);
            let step = self.kids.len() as u32;
            self.loose
                .extend(loose.map(|loose| loose.within(step, [left, top])));
            self.reach = reach(self.reach, [left, top], kid.size, kid.reach);
            self.kids.push(([left, top], Some(id)));
            return;
        }
        let top;
        if self.is_through {
            // Nothing stands between the box's own margin and the child's.
            self.before = self.before.with(kid.before);
            top = self.down;
            if kid.is_through {
                self.before = self.before.with(kid.behind);
            } else {
                self.is_through = false;
                self.down += kid.size[1];
                self.open = kid.behind;
            }
        } else {
            self.open = self.open.with(kid.before);
            top = self.down + self.open.sum();
            if kid.is_through {
                self.open = self.open.with(kid.behind);
            } else {
                self.down = top + kid.size[1];
                self.open = kid.behind;
            }
        }
        let left = left_of(style, kid.size[0], whole);
        let end = self.edges[LEFT] + left + kid.size[0] + margin(style, RIGHT, whole);
        self.across = self.across.max(end);
        let at = shifted(style, [self.edges[LEFT] + left, top], self.inner);
        let [first, last] = kid.baselines.map(|of| of.map(|baseline| top + baseline));
        self.baselines = [self.baselines[0].or(first), last.or(self.baselines[1])];
        self.reach = reach(self.reach, at, kid.size, kid.reach);
        let step = self.kids.len() as u32;
        self.loose.extend(loose.map(|loose| loose.within(step, at)));
        self.kids.push((at, Some(id)));
    }

    /// Where a child that is out of the flow would stand: below what is there, or in a line there if it was inline.
    fn leave(&mut self, style: &BoxStyle, id: BoxId, text: &TextStyle) {
        // Of a box that is empty so far it is not known where it stands, and so nothing of its margins.
        let below = match self.is_through {
            true => LayoutUnit::ZERO,
            false => self.open.sum(),
        };
        let at = [self.start(style, text), self.down + below];
        let step = self.kids.len() as u32;
        self.loose.push(Loose::new(step, id, style, text, at));
        self.kids.push((at, None));
    }

    fn start(&self, style: &BoxStyle, text: &TextStyle) -> LayoutUnit {
        let whole = self.inner.width;
        self.edges[LEFT]
            + match style.was_inline {
                true => aligned(text, whole),
                false if text.is_rtl => whole,
                false => LayoutUnit::ZERO,
            }
    }

    /// The same for the items of lines, and which of all in them an inline box holds.
    fn leave_lines(
        &mut self,
        contents: &Contents,
        inline: &Inline,
        text: &TextStyle,
        lines: &[Line],
    ) {
        // For each item that is out of the flow or has something in it that is.
        let mut found: Vec<Loose> = Vec::new();
        // The first and the last part of each inline box that holds something.
        let mut parts: HashMap<u32, [&Piece; 2], Seeded> = HashMap::default();
        for line in lines {
            let mut is_filled = false;
            // As far from the right as it is from the left, of a line that goes from there: see the residual of `lines` about both.
            let ends = line
                .pieces
                .iter()
                .map(|piece| (piece.at[0], piece.at[0] + piece.size[0]));
            let ends = ends.reduce(|was, new| (was.0.min(new.0), was.1.max(new.1)));
            let (left, right) = ends.unwrap_or_default();
            for piece in &line.pieces {
                match (&inline.items[piece.item as usize], piece.shows) {
                    (Item::Aside(id), Shows::Away) => {
                        let style = &contents.get(*id).style;
                        let below = if is_filled {
                            line.height
                        } else {
                            LayoutUnit::ZERO
                        };
                        let at = match style.was_inline {
                            true if text.is_rtl => [left + right - piece.at[0], line.top],
                            true => [piece.at[0], line.top],
                            false => [self.start(style, text), line.top + below],
                        };
                        found.push(Loose::new(piece.item, *id, style, text, at));
                    }
                    (_, Shows::Box(_)) => {
                        let kid = self.boxes[piece.item as usize].as_ref();
                        let loose = &kid.expect("it is laid out").fragment.loose;
                        found.extend(loose.iter().map(|of| of.within(piece.item, piece.at)));
                        is_filled = true;
                    }
                    (Item::Open(style, _), _) if style.holds != Holds::None => {
                        let parts = parts.entry(piece.item).or_insert([piece; 2]);
                        parts[1] = piece;
                    }
                    (_, Shows::Text(..)) => is_filled |= !piece.size[0].is_zero(),
                    _ => {}
                }
            }
        }
        // The inline boxes around each that hold something, the innermost last.
        let mut found = found.into_iter().peekable();
        let mut open: Vec<Option<(Holds, Area, bool)>> = Vec::new();
        for (at, item) in inline.items.iter().enumerate() {
            if found.peek().is_none() {
                break;
            }
            match item {
                Item::Open(style, text) => open.push(parts.get(&(at as u32)).map(|parts| {
                    let area = inline_area(style, *parts);
                    (style.holds, area, text.is_rtl)
                })),
                Item::Close => {
                    open.pop();
                }
                _ => {}
            }
            while let Some(loose) =
                found.next_if(|loose| loose.way.steps().next() == Some(at as u32))
            {
                let mut around = open.iter().rev().flatten();
                match around.find(|(holds, ..)| holds.takes(&loose)) {
                    Some((_, around, is_rtl)) => self.held.push(Waits {
                        loose,
                        around: *around,
                        is_rtl: *is_rtl,
                    }),
                    None => self.loose.push(loose),
                }
            }
        }
        debug_assert!(
            found.peek().is_none(),
            "the lines have their items in their order"
        );
    }

    /// How high the border box is that so high a content with its edges would make.
    pub(crate) fn outer_height(&self, space: Space, content: LayoutUnit) -> LayoutUnit {
        let style: &BoxStyle = &self.style;
        let said = height_of(style, space, &self.edges);
        let of = |size: &Size| said_height(style, size, space, &self.edges);
        let by_ratio = || {
            let own = form::by_ratio(style, &self.edges, 1, self.width)?;
            Some(match form::holds_content(style, 1) {
                true => own.max(content),
                false => own,
            })
        };
        let height = said.or_else(by_ratio).unwrap_or(content);
        let height = height
            .min(of(&style.most[1]).unwrap_or(LayoutUnit::MAX))
            .max(of(&style.least[1]).unwrap_or(LayoutUnit::ZERO));
        match style.ratio {
            Some(_) => height,
            None => height.max(filling(style, space).unwrap_or(LayoutUnit::ZERO)),
        }
    }

    /// The fragment, whose content ends so far down, or is so high where it is of lines.
    fn finish(
        &mut self,
        space: Space,
        content: LayoutUnit,
        lines: Option<Vec<crate::fragment::Line>>,
    ) -> Fragment {
        let own = self.style.clone();
        let style: &BoxStyle = &own;
        let own = Strut::of(margin(style, BOTTOM, space.width));
        let mut end = match lines {
            Some(_) => self.edges[TOP] + content,
            None => content,
        };
        let mut open = self.open;
        let is_context = is_shut(style, space);
        let is_shut = is_context || !self.edges[BOTTOM].is_zero();
        if is_shut && !self.is_through {
            end += open.sum();
            open = Strut::default();
        }
        let content = end + self.edges[BOTTOM] + self.bars[1];
        let height = self.outer_height(space, content);
        let said = height_of(style, space, &self.edges);
        // The margins of the last child go out below only where the box ends with it.
        if height != content || said.is_some() {
            open = Strut::default();
        }
        let is_through = self.is_through && !is_shut && height.is_zero();
        let mut before = self.before;
        let mut behind = own.with(open);
        if self.is_through && !is_through && !is_shut {
            behind = own;
        }
        if is_context {
            before = Strut::of(margin(style, TOP, space.width));
            behind = own;
        }
        let parts = match lines {
            Some(lines) => Parts::Lines(lines),
            None => Parts::Blocks(std::mem::take(&mut self.kids)),
        };
        // css-overflow-3 §2.2: the padding stands behind the content that a box scrolls.
        let padding = padding(style, space.width);
        let flow = match style.scrolls() {
            true => {
                let end = self.end.unwrap_or(end);
                [self.across + padding[RIGHT], end + padding[BOTTOM]]
            }
            false => [LayoutUnit::ZERO; 2],
        };
        Fragment {
            size: [self.width, height],
            reach: self.reach,
            inside: [0, 1].map(|axis: usize| self.reach[axis].max(flow[axis])),
            padding,
            ends: [self.across, self.end.unwrap_or(end)],
            asks_height: false,
            is_asked: false,
            bars: self.bars,
            parts,
            before,
            behind,
            is_through,
            // css-align-3 §9.1: that of something which is scrolled away counts as one at the border.
            baselines: match style.scrolls() {
                true => {
                    let within = |of: LayoutUnit| of.min(height).max(LayoutUnit::ZERO);
                    self.baselines.map(|of| of.map(within))
                }
                false => self.baselines,
            },
            loose: Vec::new(),
            away: Vec::new(),
            drawn: self.drawn.take(),
        }
    }
}

/// css-position-3 §2.1: what an inline box is around, from the padding edge of its first part to that of its last one.
fn inline_area(style: &BoxStyle, [first, last]: [&Piece; 2]) -> Area {
    let start = [LEFT, TOP].map(|side| style.border[side]);
    let end = [RIGHT, BOTTOM].map(|side| style.border[side]);
    let start = [0, 1].map(|axis: usize| first.at[axis] + start[axis]);
    let size = [0, 1].map(|axis: usize| {
        let end = last.at[axis] + last.size[axis] - end[axis];
        (end - start[axis]).or_zero()
    });
    [start, size]
}

/// css-overflow-3 §2.2 Scrollable Overflow: how far a box goes with one more in it, at a place, of a size and with what goes further.
pub(crate) fn reach(was: Point, at: Point, size: Point, further: Point) -> Point {
    [0, 1].map(|axis: usize| was[axis].max(at[axis] + size[axis].max(further[axis])))
}

/// CSS 2 §9.4.3 Relative positioning.
pub fn shifted(style: &BoxStyle, at: Point, inner: Space) -> Point {
    if style.position != Position::Relative {
        return at;
    }
    let of = |side: usize, whole: Option<LayoutUnit>| match &style.inset[side] {
        Some(length @ Length::Of(_)) => Some(length.get(LayoutUnit::ZERO)),
        Some(length) => Some(length.get(whole?)),
        None => None,
    };
    let across = of(LEFT, Some(inner.width)).or(of(RIGHT, Some(inner.width)).map(|right| -right));
    let down = of(TOP, inner.height).or(of(BOTTOM, inner.height).map(|bottom| -bottom));
    [
        at[0] + across.unwrap_or_default(),
        at[1] + down.unwrap_or_default(),
    ]
}
