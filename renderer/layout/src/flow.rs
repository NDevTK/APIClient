//! CSS 2 §9.4.1 Block formatting contexts and §10 Visual formatting model details: the fragment of a box in a space. A box that is laid
//! out within another is a frame of `Layouter::stack`, so no page decides how deep this program goes, and it rests between two frames.
//!
//! Residual. Not covered: tables, whose children are blocks; vertical writing; form controls; and a root that is out of the flow. The next
//! diffs build: each of them. Absence shows as: a page whose rows and cells stand one below the other.

use crate::away::{Placed, Placing, Waits, ends};
use crate::bars::Bars;
use crate::columns::page::{Broke, Broken, Page, Turn};
use crate::fields::{Field, Rows, Wide};
use crate::floats::{Beside, BesideId, Floats};
use crate::form;
use crate::fragment::{
    Away, Extent, Fragment, FragmentId, Grown, Line, Loose, Parts, Piece, Point, Shows, Stand,
    Strut,
};
use crate::grid::{self, Drawn, Given, GivenId};
use crate::lines::{
    Boxed, Breaker, Breaking, Faces, Measured, Measuring, aligned, intrinsic, line_height,
};
use crate::lists;
use crate::place::Area;
use crate::store::{BoxId, Contents, One};
use crate::style::{
    Align, Aligned, BOTTOM, BoxStyle, Holds, Inner, LEFT, Length, Overflow, Part, Position, RIGHT,
    Side, Sides, Size, Standing, TOP, TextAlign, TextStyle,
};
use crate::tree::{BoxNode, Content, Inline, InnerSize, Item, Natural};
use crate::unit::LayoutUnit;
use renderer_base::Work;
use renderer_base::hash::Seeded;
use renderer_dom::Node;
use renderer_heap::Ref;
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
    /// It is the root's, or that of the legend of a fieldset: margins of what is in it stay there.
    pub is_first: bool,
    /// Quirks Mode §3.5 "The percentage height calculation quirk": boxes in one whose height is not said go by the height around it.
    pub is_quirky: bool,
    /// The text of the box around goes from the right.
    pub is_rtl: bool,
    /// It is an item of a flex or grid container, which decides its size across and down.
    pub is_item: bool,
    pub sets: [Set; 2],
    /// Where a block stands in the width, if it says so or what is around it does: see `State::justified`.
    pub justify: Option<Aligned>,
    /// The floats beside it: across from the left of the content around it, and down from its own border.
    pub beside: BesideId,
    /// How much of the width such floats have that it does not go around.
    pub taken: LayoutUnit,
    /// How much further down the content of a table's cell stands in it.
    pub above: LayoutUnit,
    /// By how much the width is less than what the paddings are shares of, those at the left and the right and those above and below: a cell
    /// has the latter of the whole table, and the content box of a fieldset those of the fieldset.
    pub more: Point,
    /// The columns that it goes down through.
    pub page: Option<Page>,
    /// How many lines are left for it and what is behind it: see `Clamp`.
    pub clamp: Option<i32>,
    /// Of a subgrid: what it has of the grid around it, across and down.
    pub given: [GivenId; 2],
}

impl Space {
    /// What percentages of the paddings at the left and the right are of, and those above and below.
    pub(crate) fn whole(&self) -> Point {
        self.more.map(|more| self.width + more)
    }

    /// One of a width and of no known height, for a box that is as wide as its content.
    pub(crate) fn open(width: LayoutUnit) -> Space {
        Space {
            width,
            height: None,
            fits: true,
            is_first: false,
            is_quirky: false,
            is_rtl: false,
            is_item: false,
            sets: [Set::Own; 2],
            justify: None,
            beside: BesideId::NONE,
            taken: LayoutUnit::ZERO,
            above: LayoutUnit::ZERO,
            more: [LayoutUnit::ZERO; 2],
            page: None,
            clamp: None,
            given: [GivenId::default(); 2],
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
    /// The texts of boxes that have lines, which have the same widths in any space.
    measured: HashMap<BoxId, Arc<Measured>, Seeded>,
    /// The one whose texts were being measured last.
    measuring: Option<(BoxId, Measuring)>,
    /// What spaces name.
    beside: Vec<Arc<Beside>>,
    beside_numbers: HashMap<Arc<Beside>, BesideId, Seeded>,
    pub(crate) given: Vec<Arc<Given>>,
    pub(crate) given_numbers: HashMap<Arc<Given>, GivenId, Seeded>,
    /// What was made of the containers for each of their sizes.
    grown: HashMap<(BoxId, InnerSize), BoxId, Seeded>,
}

/// A container that is to be made for the size that it has, before anything around it goes on.
#[derive(Clone, Copy, Debug)]
pub struct Asked {
    pub of: Ref<Node>,
    pub id: BoxId,
    pub size: InnerSize,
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
    reach: Extent,
    window: Window,
    root: BoxId,
    asked: Option<Asked>,
    /// The document goes over the window's right or its lower edge. A scroll bar that came for it stays.
    is_over: [bool; 2],
}

/// What the page is seen through.
#[derive(Clone, Debug)]
pub struct Window {
    pub size: Point,
    pub overflow: [Overflow; 2],
    pub bars: Bars,
    /// The document is in quirks mode.
    pub is_quirky: bool,
    /// Its text goes from the right.
    pub is_rtl: bool,
    /// The bar down is at its left then: in Chrome 159 that of a frame, and not of the page's window.
    pub is_bar_left: bool,
}

impl Default for Window {
    fn default() -> Window {
        Window {
            size: [LayoutUnit::ZERO; 2],
            overflow: [Overflow::Visible; 2],
            bars: Bars::plain(1.0),
            is_quirky: false,
            is_rtl: false,
            is_bar_left: false,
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
        Frame::Layout(Box::new(Layout::new(id, space)))
    }

    fn measure(id: BoxId) -> Frame {
        Frame::Measure(Measure {
            id,
            at: 0,
            found: [LayoutUnit::ZERO; 2],
            beside: [LayoutUnit::ZERO; 2],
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
    /// The children that begin a column for what stands behind them.
    starts: Vec<usize>,
    /// Its lines are as many as `-webkit-line-clamp` says, so that none is cut.
    is_uncut: bool,
    /// It is finished but for the boxes that it holds, which are placed.
    fragment: Option<Fragment>,
    /// As in the fragment of it.
    grown: Option<Grown>,
}

impl Layout {
    fn new(id: BoxId, space: Space) -> Layout {
        Layout {
            id,
            space,
            is_over: [false; 2],
            state: None,
            starts: Vec::new(),
            is_uncut: false,
            fragment: None,
            grown: None,
        }
    }
}

/// A box whose width is known.
pub(crate) struct State {
    /// What its style says where its container leaves that to it.
    pub(crate) style: Arc<BoxStyle>,
    /// That of its border box.
    pub(crate) width: LayoutUnit,
    /// Its borders and paddings.
    pub(crate) edges: Sides<LayoutUnit>,
    /// What its children are laid out in.
    pub(crate) inner: Space,
    /// How many children or items are done.
    at: usize,
    /// How far down the children go, the margins of the last one that are still open, and those that go out above.
    pub(crate) down: LayoutUnit,
    pub(crate) open: Strut,
    before: Strut,
    /// Nothing of the box stands above its children's margins that they do not collapse with.
    is_through: bool,
    /// The open margins are those of a box that is below floats, which do not go out of this one: CSS 2 §8.3.1.
    is_cleared: bool,
    pub(crate) kids: Vec<(Point, Option<FragmentId>)>,
    /// The number of the child that each of these is of, in a container with columns, whose strips have one for each row of them.
    pub(crate) numbers: Vec<u32>,
    /// From its own corner.
    floats: Floats,
    /// Where the child that is being laid out would stand.
    tried: Option<Tried>,
    lines: Breaking,
    /// What is in them and out of the flow, and which of those an inline box in the lines holds.
    pub(crate) loose: Vec<Loose>,
    held: Vec<Waits>,
    /// How far right and down they go.
    pub(crate) reach: Extent,
    /// Where the first of them begins.
    first: Point,
    /// Those of items of lines.
    boxes: Vec<Option<Boxed>>,
    pub(crate) baselines: [Option<LayoutUnit>; 2],
    /// As in its fragment.
    pub(crate) bars: Point,
    /// Whether the first of them is not there, where it has room.
    is_gutter: bool,
    /// From where to where the margins of what is in its flow go to the sides, and how far down where that is not where its content ends.
    pub(crate) across: [LayoutUnit; 2],
    pub(crate) end: Option<LayoutUnit>,
    /// How far up they go in a container whose items go upwards.
    pub(crate) start: Option<LayoutUnit>,
    /// As in the fragment of a table.
    pub(crate) frame: Option<Area>,
    /// As in that of a fieldset.
    pub(crate) gap: Option<Area>,
    pub(crate) slots: Option<Arc<[Vec<[LayoutUnit; 2]>; 2]>>,
    /// How high its border box is, where that is known with what is in it.
    pub(crate) settled: Option<LayoutUnit>,
    /// The tracks of a grid.
    pub(crate) drawn: Option<Arc<Drawn>>,
    /// What is a share of its height is one of the height around it.
    passes: bool,
    /// Its text goes from the right.
    is_rtl: bool,
    pub(crate) broken: Broken,
    /// What the child that is being laid out was last.
    asked: Space,
    /// `justify-items`, and what its text has for the blocks in it.
    justify: Option<Aligned>,
    /// Of a box whose children are blocks, lines or columns: see `BoxStyle::standing`.
    ///
    /// Residual. Not covered: one that columns cut. The next diff builds: the first part with its height, whose content is what goes down
    /// in it. Absence shows as: in columns a box with `align-content: center` has what is in it at its top.
    standing: Option<(Standing, bool)>,
    divides: bool,
    align: TextAlign,
}

/// A place for a child, by which floats are beside it.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Tried {
    /// That of its upper border.
    top: LayoutUnit,
    /// As in its space.
    taken: LayoutUnit,
    /// It is not the first place.
    is_again: bool,
}

/// What comes of a fragment that a child has.
enum Stands {
    /// It has its place: that of its border box.
    There(Point),
    /// It is to be laid out for this one.
    Again(Tried),
}

pub(crate) struct Measure {
    id: BoxId,
    at: usize,
    found: Point,
    /// How wide the floats are that the next child may stand beside, at the left and at the right.
    beside: Point,
    boxes: Vec<Option<Point>>,
}

impl Measure {
    /// css-sizing-3 §5.1: a child counts with the floats that it stands beside where nothing is cut, as Chrome 159 has them: beside
    /// one that no float may overlap, and beside lines. `widths` are with its margins.
    fn take(&mut self, style: &BoxStyle, is_whole: bool, [least, most]: Point) {
        let is_floating = style.is_floating();
        if is_floating || is_whole {
            self.found[1] = self.found[1].max(self.beside[0] + self.beside[1]);
            for (side, clears) in self.beside.iter_mut().zip(style.clear) {
                if clears {
                    *side = LayoutUnit::ZERO;
                }
            }
        }
        let [left, right] = self.beside;
        let whole = if is_floating {
            self.beside[usize::from(style.float == Side::Right)] += most;
            self.beside[0] + self.beside[1]
        } else if is_whole {
            let margins = [LEFT, RIGHT].map(|side| margin(style, side, LayoutUnit::ZERO));
            let more = |own: LayoutUnit, margin: LayoutUnit| match own.is_zero() {
                true => LayoutUnit::ZERO,
                false => (own - margin).or_zero(),
            };
            most + more(left, margins[0]) + more(right, margins[1])
        } else if style.is_anonymous {
            most + left + right
        } else {
            most
        };
        self.found = [self.found[0].max(least), self.found[1].max(whole)];
        if !is_floating {
            self.beside = [LayoutUnit::ZERO; 2];
        }
    }
}

pub(crate) fn margin(style: &BoxStyle, side: usize, whole: LayoutUnit) -> LayoutUnit {
    let margin = style.margin[side].as_ref();
    margin.map_or(LayoutUnit::ZERO, |margin| margin.get(whole))
}

/// The paddings: see `Space::whole`.
fn padding(style: &BoxStyle, whole: Point) -> Sides<LayoutUnit> {
    let of = |side: usize| whole[usize::from(side == TOP || side == BOTTOM)];
    [TOP, RIGHT, BOTTOM, LEFT].map(|side| style.padding[side].get(of(side)).or_zero())
}

/// Borders and paddings.
pub(crate) fn edges(style: &BoxStyle, whole: Point) -> Sides<LayoutUnit> {
    let padding = padding(style, whole);
    [TOP, RIGHT, BOTTOM, LEFT].map(|side| style.border[side] + padding[side])
}

/// Whether the box begins a formatting context of its own, which no margin goes out of: CSS 2 §9.4.1.
fn is_context(style: &BoxStyle) -> bool {
    style.inner != Inner::Flow
        || style.columns.is_some()
        || style.scrolls()
        || style.is_floating()
        || style.is_out_of_flow()
        || style.is_alone
        || style.container[0]
        || style.standing.is_some()
        || style.outer == crate::style::Outer::Inline
}

/// CSS 2 §9.5: whether no float may overlap a box, since it begins a formatting context or shows something of its own.
fn is_whole(style: &BoxStyle, fragment: &Fragment) -> bool {
    is_context(style) || fragment.is_replaced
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
    let edges = edges(style, space.whole());
    let around = [edges[LEFT] + edges[RIGHT], edges[TOP] + edges[BOTTOM]];
    for (axis, set) in space.sets.into_iter().enumerate() {
        own.size[axis] = match set {
            Set::Own => continue,
            Set::Content => Size::Auto,
            Set::To(size) | Set::Loose(size) => {
                let inner = (size - around[axis]).or_zero();
                let by_border = style.by_border || !space.above.is_zero();
                Size::Of(Length::Of(if by_border { size } else { inner }))
            }
        };
        (own.least[axis], own.most[axis]) = (Size::Auto, Size::Auto);
    }
    // With what is above the content of a cell its edges are others.
    own.by_border |= !space.above.is_zero();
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
            reach: Extent::default(),
            window,
            root,
            asked: None,
            is_over: [false; 2],
        }
    }

    /// What it waits for where a step is not ready: see `Layouter::grow`.
    pub fn asked(&mut self) -> Option<Asked> {
        self.asked.take()
    }

    /// The width of the window's scroll bar at its right, and the height of that below.
    pub fn bars(&self) -> Point {
        // css-overflow-3 §3.3: what neither the root nor its body says is `auto` for the window.
        let overflow = self.window.overflow.map(|of| match of {
            Overflow::Visible => Overflow::Auto,
            of => of,
        });
        bars(overflow, &self.window.bars, self.is_over)
    }

    /// The same without the room for one that is not there.
    pub fn shown_bars(&self) -> Point {
        let mut bars = self.bars();
        let is_there = self.is_over[1] && self.window.overflow[1] != Overflow::Hidden;
        if !is_there && self.window.overflow[1] != Overflow::Scroll {
            bars[0] = LayoutUnit::ZERO;
        }
        bars
    }

    /// Whether the first of them is at the left.
    pub fn is_bar_left(&self) -> bool {
        self.window.is_bar_left
    }

    /// The window without its scroll bars.
    pub fn room(&self) -> Point {
        let bars = self.bars();
        [0, 1].map(|axis: usize| (self.window.size[axis] - bars[axis]).max(LayoutUnit::ZERO))
    }

    /// The same with its place in the window.
    pub fn port(&self) -> Area {
        let left = match self.window.is_bar_left {
            true => self.bars()[0],
            false => LayoutUnit::ZERO,
        };
        [[left, LayoutUnit::ZERO], self.room()]
    }

    /// The root's fragment, once it is laid out.
    pub fn fragment(&self) -> FragmentId {
        self.laid.expect("it ran to its end")
    }

    /// Where the corner of the root's border box is: its margins keep it off the window's edge, and its insets move it.
    ///
    /// Residual. Not covered: a root that is out of the flow and has both insets of an axis, by which its size and its margins go. The next diff
    /// builds: `Placing` for the root too. Absence shows as: a page whose `html` has `position: absolute; inset: 0` and is as wide as its
    /// text.
    pub fn corner(&self, contents: &Contents, root: &Fragment) -> Point {
        let style = &contents.get(self.root).style;
        let [start, room] = self.port();
        let left = left_of(style, root.size[0], room[0], (None, self.window.is_rtl));
        let at = [start[0] + left, root.before.sum()];
        if !style.is_out_of_flow() {
            return shifted(style, at, self.space(contents));
        }
        [(LEFT, RIGHT), (TOP, BOTTOM)].map(|(first, last)| {
            let axis = usize::from(first == TOP);
            let inset = |side: usize| style.inset[side].as_ref().map(|of| of.get(room[axis]));
            let end =
                |of: LayoutUnit| room[axis] - of - root.size[axis] - margin(style, last, room[0]);
            let from = inset(first).map(|of| of + margin(style, first, room[0]));
            let from = from.or(inset(last).map(end));
            from.map_or(at[axis], |of| start[axis] + of)
        })
    }

    /// cssom-view-1 §2 "scrolling area" of the window, which goes to the left where the text goes from the right.
    pub fn area(&self, contents: &Contents, root: &Fragment) -> Extent {
        let (corner, [start, room]) = (self.corner(contents, root), self.port());
        let own = [LayoutUnit::ZERO, root.behind.sum()];
        let end = [0, 1].map(|axis: usize| start[axis] + room[axis]);
        let mut area = Extent {
            from: start,
            to: [0, 1].map(|axis: usize| {
                let own = corner[axis] + (root.size[axis] + own[axis]).max(root.reach.to[axis]);
                own.max(end[axis]).max(self.reach.to[axis])
            }),
        };
        if self.window.is_rtl {
            let left = (corner[0] + root.reach.from[0]).min(self.reach.from[0]);
            (area.from[0], area.to[0]) = (left.min(start[0]), end[0]);
        }
        area
    }

    fn space(&self, contents: &Contents) -> Space {
        Space {
            width: self.room()[0],
            height: Some(self.room()[1]),
            fits: contents.get(self.root).style.is_out_of_flow(),
            is_first: true,
            is_quirky: self.window.is_quirky,
            is_rtl: self.window.is_rtl,
            is_item: false,
            sets: [Set::Own; 2],
            justify: None,
            beside: BesideId::NONE,
            taken: LayoutUnit::ZERO,
            above: LayoutUnit::ZERO,
            more: [LayoutUnit::ZERO; 2],
            page: None,
            clamp: None,
            given: [GivenId::default(); 2],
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
                    self.lay(run, run.root, run.space(contents));
                    continue;
                };
                if let Some(placed) = run.placed.take() {
                    self.placed_in_window(run, placed);
                }
                let (area, room) = (run.area(contents, self.get(id)), run.room());
                let bars = run.bars();
                run.is_over = [0, 1].map(|axis: usize| {
                    run.is_over[axis] || is_more(area.to[axis] - area.from[axis], room[axis])
                });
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
            debug_assert!(run.asked.is_none(), "what it asked for is made first");
            work.charge(1);
            match frame {
                Frame::Layout(layout) => self.layout(run, contents, layout, (faces, work)),
                Frame::Measure(measure) => self.measure(run, contents, measure, (faces, work)),
                Frame::Place(placing) => self.place(run, contents, placing),
            }
            if run.asked.is_some() {
                return Poll::Pending;
            }
        }
    }

    /// css-position-3 §2.1: the window holds what nothing else does.
    fn place_in_window(&self, run: &mut Run, contents: &Contents, id: FragmentId) {
        let root = self.get(id);
        let corner = run.corner(contents, root);
        let around = run.port();
        let is_rtl = contents.get(run.root).text.is_rtl;
        let waits = root.loose.iter().map(|loose| Waits {
            scrolls: !loose.is_fixed,
            loose: loose.moved(corner).in_window(around[1], is_rtl),
            around,
            is_rtl,
        });
        let placing = Placing::new(waits.collect(), Some((around, is_rtl)), true);
        run.stack.push(Frame::Place(Box::new(placing)));
    }

    fn placed_in_window(&self, run: &mut Run, placed: Placed) {
        debug_assert!(placed.loose.is_empty(), "the window holds all");
        // Chrome 159 does not let the window scroll to what is in the top layer.
        let flowing = placed.away.iter();
        let flowing = flowing.filter(|away| !away.is_fixed && !away.is_top);
        run.reach = flowing.fold(Extent::NONE, |was, away| {
            let fragment = self.get(away.fragment);
            was.with(away.at, fragment.extent())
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

    /// The number of what a box at a place, from the corner of the one around it, knows of the floats there.
    fn beside(&mut self, floats: &Floats, at: Point) -> BesideId {
        let own = floats.from(at);
        if own.is_empty() {
            return BesideId::NONE;
        }
        if let Some(known) = self.beside_numbers.get(&own) {
            return *known;
        }
        let own = Arc::new(own);
        self.beside.push(own.clone());
        let id = BesideId(self.beside.len() as u32);
        self.beside_numbers.insert(own, id);
        id
    }

    /// What a child that has a fragment already is laid out in for a place.
    fn space_at(&mut self, state: &State, node: &BoxNode, kid: &Fragment, at: Tried) -> Space {
        let beside = match is_whole(&node.style, kid) {
            true => BesideId::NONE,
            false => self.beside(&state.floats, [state.edges[LEFT], at.top]),
        };
        Space {
            beside,
            taken: at.taken,
            ..state.space_of(node)
        }
    }

    /// What a container is for its size.
    pub fn grow(&mut self, asked: Asked, made: BoxId) {
        let old = self.grown.insert((asked.id, asked.size), made);
        debug_assert!(
            old.is_none_or(|old| old == made),
            "what is in a container follows from its key and its size"
        );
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

    /// Whether the texts of a box were, so that their faces are there.
    pub(crate) fn has_measured(&self, id: BoxId) -> bool {
        self.measured.contains_key(&id)
    }

    fn measured(
        &mut self,
        id: BoxId,
        inline: &Inline,
        style: &TextStyle,
        faces: &mut dyn Faces,
        work: &mut Work,
    ) -> Poll<Arc<Measured>> {
        if let Some(measured) = self.measured.get(&id) {
            return Poll::Ready(measured.clone());
        }
        let own = self.measuring.take().filter(|(of, _)| *of == id);
        let mut own = own.map_or_else(|| Measuring::new(inline, style), |(_, own)| own);
        let Poll::Ready(measured) = own.step((inline, style), faces, work) else {
            self.measuring = Some((id, own));
            return Poll::Pending;
        };
        let measured = Arc::new(measured);
        self.measured.insert(id, measured.clone());
        Poll::Ready(measured)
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
        (faces, work): (&mut dyn Faces, &mut Work),
    ) {
        let node = contents.get(layout.id);
        if let Some(mut fragment) = layout.fragment.take() {
            let placed = run.placed.take().expect("what it holds is placed");
            for away in &placed.away {
                let kid = self.get(away.fragment);
                fragment.reach = fragment.reach.with(away.at, kid.extent());
                if let Some(extent) = kid.extent() {
                    let inside = fragment.inside.unwrap_or(Extent::NONE);
                    fragment.inside = Some(inside.with(away.at, Some(extent)));
                }
            }
            fragment.loose.extend(placed.loose);
            fragment.away = placed.away;
            self.finish(run, layout, fragment);
            return;
        }
        let Some(state) = &mut layout.state else {
            let place = run.stack.len();
            match self.begun(
                run,
                contents,
                layout.id,
                layout.space,
                (layout.is_over, layout.is_uncut),
            ) {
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
            Content::Replaced(natural, kids) => {
                let fragment = replaced(*natural, layout.space, state);
                let (corner, inner) = {
                    let [corner, port] = fragment.port(&state.style);
                    let of = |side: usize| fragment.padding[side];
                    let start = [corner[0] + of(LEFT), corner[1] + of(TOP)];
                    let less = [of(LEFT) + of(RIGHT), of(TOP) + of(BOTTOM)];
                    (
                        start,
                        [0, 1].map(|axis: usize| (port[axis] - less[axis]).or_zero()),
                    )
                };
                if let Some(done) = run.done.take().filter(|_| state.at > 0) {
                    let step = state.at as u32 - 1;
                    let loose = self.get(done).loose.iter();
                    state
                        .loose
                        .extend(loose.map(|loose| loose.within(step, corner)));
                    state.kids.push((corner, Some(done)));
                }
                if let Some(kid) = kids.get(state.at) {
                    state.at += 1;
                    let size = &contents.get(*kid).style.size;
                    let sets = [0, 1].map(|axis: usize| match &size[axis] {
                        Size::Of(length) => Set::To(length.get(inner[axis]).or_zero()),
                        _ => unreachable!("`Styles::drawn` gives it a length"),
                    });
                    let space = Space {
                        height: Some(inner[1]),
                        sets,
                        ..Space::open(inner[0])
                    };
                    run.stack.push(Frame::Layout(layout));
                    self.lay(run, *kid, space);
                    return;
                }
                Fragment {
                    parts: Parts::Blocks(std::mem::take(&mut state.kids)),
                    ..fragment
                }
            }
            Content::Table(table) => {
                let is_rtl = node.text.is_rtl;
                match self.table(contents, state, layout.space, table, is_rtl) {
                    Ok(content) => state.finish(layout.space, content, None),
                    Err(waits) => {
                        run.stack.push(Frame::Layout(layout));
                        run.stack.extend(waits);
                        return;
                    }
                }
            }
            Content::Part(_) => unreachable!("the table makes the fragments of its parts"),
            Content::Later(later) => {
                let (id, space) = (layout.id, layout.space);
                if state.at > 0 {
                    let done = run.done.take().expect("it was laid out as it is made");
                    self.put((id, space), done);
                    run.done = Some(done);
                    return;
                }
                let size = state.size();
                let made = self.grown.get(&(id, size)).copied();
                state.at = usize::from(made.is_some());
                run.stack.push(Frame::Layout(layout));
                let Some(made) = made else {
                    let of = later.of;
                    run.asked = Some(Asked { of, id, size });
                    return;
                };
                run.done = self.known(made, space);
                if run.done.is_none() {
                    let layout = Layout {
                        grown: Some(Grown { id: made, size }),
                        ..Layout::new(made, space)
                    };
                    run.stack.push(Frame::Layout(Box::new(layout)));
                }
                return;
            }
            Content::Columns(kids) => match self.columns(contents, state, kids, node.text.is_rtl) {
                Ok(content) => state.finish(layout.space, content, None),
                Err(waits) => {
                    run.stack.push(Frame::Layout(layout));
                    run.stack.extend(waits);
                    return;
                }
            },
            Content::Fieldset(kids) => {
                let (space, is_rtl) = (layout.space, node.text.is_rtl);
                match self.fieldset(contents, state, space, kids, is_rtl) {
                    Ok(content) => {
                        // A bar that comes for the content makes the fieldset wider where that is as wide as what is in it.
                        let last = state.kids.last().and_then(|(_, id)| *id);
                        let has_bar =
                            last.is_some_and(|id| !self.get(id).shown_bars()[0].is_zero());
                        if has_bar && !layout.is_over[1] {
                            (layout.is_over[1], layout.state) = (true, None);
                            run.stack.push(Frame::Layout(layout));
                            return;
                        }
                        state.finish(space, content, None)
                    }
                    Err(waits) => {
                        run.stack.push(Frame::Layout(layout));
                        run.stack.extend(waits);
                        return;
                    }
                }
            }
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
                if let Some(done) = run.done.take().filter(|_| state.at > 0) {
                    let id = kids[state.at - 1];
                    let own = contents.get(id);
                    let kid = self.get(done).clone();
                    let tried = state.tried.take();
                    if own.style.is_marker {
                        let start = beside(own, faces, kid.size[0]);
                        state.put_beside(done, &kid, start);
                    } else {
                        match state.stands(own, &kid, None, tried) {
                            Stands::There([_, from]) if own.style.is_floating() => {
                                if let Some(page) = state.float(own, done, &kid, from) {
                                    let page = Some(page);
                                    let space = Space {
                                        page,
                                        ..state.asked
                                    };
                                    run.stack.push(Frame::Layout(layout));
                                    self.lay(run, id, space);
                                    return;
                                }
                            }
                            Stands::There(at) => {
                                let (node, number) = (own, state.at - 1);
                                let numbers = [number, kids.len()];
                                match state.turn(node, &kid, numbers, at[1], &layout.starts) {
                                    Turn::Place(top, end) => {
                                        state.place(node, done, &kid, [at[0], top], end);
                                        state.count(&kid);
                                        state.placed(node, &kid, number, top);
                                    }
                                    Turn::Ask(page) => {
                                        // One that goes on to the next column has other floats beside it.
                                        let mut asked = state.asked;
                                        let top = state.broken.asked().unwrap_or(at[1]);
                                        if top != at[1] && !state.floats.is_empty() {
                                            let tried = Tried {
                                                top,
                                                taken: LayoutUnit::ZERO,
                                                is_again: true,
                                            };
                                            asked = self.space_at(state, own, &kid, tried);
                                        }
                                        let space = Space {
                                            page: Some(page),
                                            ..asked
                                        };
                                        state.tried = tried;
                                        run.stack.push(Frame::Layout(layout));
                                        self.lay(run, id, space);
                                        return;
                                    }
                                    Turn::Begins(number) => {
                                        layout.starts.push(number);
                                        layout.state = None;
                                        run.stack.push(Frame::Layout(layout));
                                        return;
                                    }
                                }
                            }
                            Stands::Again(tried) => {
                                let space = self.space_at(state, own, &kid, tried);
                                state.tried = Some(tried);
                                state.asked = space;
                                run.stack.push(Frame::Layout(layout));
                                self.lay(run, id, space);
                                return;
                            }
                        }
                    }
                }
                while let Some(kid) = kids.get(state.at) {
                    let own = contents.get(*kid);
                    let style = &own.style;
                    state.at += 1;
                    if style.is_out_of_flow() {
                        state.leave(style, *kid, &node.text);
                        continue;
                    }
                    let space = state.space_of(own);
                    state.asked = space;
                    run.stack.push(Frame::Layout(layout));
                    self.lay(run, *kid, space);
                    return;
                }
                if let Some(field) = &node.field {
                    let rows = match field.rows {
                        // Its face may be one that nobody asked for: there may be no text in it.
                        Rows::Own => None,
                        Rows::Lines(count) => {
                            let metrics = faces.metrics(&node.text);
                            Some(line_height(metrics, &node.text).times(count as f32))
                        }
                        Rows::Letters(around) => {
                            let metrics = faces.metrics(&node.text);
                            Some(
                                metrics.ascent + metrics.descent + LayoutUnit::whole(around as i32),
                            )
                        }
                        Rows::Items(count) => {
                            let kids = kids.iter().copied().zip(state.kids.iter().map(|kid| kid.1));
                            let highest = self.highest_row(contents, kids.collect(), work);
                            // ListBoxDefaultItemHeight, where there is none.
                            let row = highest.unwrap_or_else(|| {
                                let metrics = faces.metrics(&node.text);
                                metrics.ascent + metrics.descent + LayoutUnit::whole(1)
                            });
                            Some(row.times(count as f32))
                        }
                    };
                    state.settle(field, layout.space, rows);
                }
                let content = state.down;
                state.finish(layout.space, content, None)
            }
            Content::Lines(inline) => {
                if let Some(id) = run.done.take().filter(|_| state.at > 0) {
                    let last = state.lines.block().unwrap_or(state.at - 1);
                    let (Item::Atomic(kid) | Item::Aside(kid) | Item::Block(kid)) =
                        &inline.items[last]
                    else {
                        unreachable!("only a box is laid out");
                    };
                    state.boxes[last] = Some(Boxed {
                        style: contents.get(*kid).style.clone(),
                        id,
                        fragment: self.get(id).clone(),
                        justify: contents.get(*kid).text.justify,
                    });
                }
                while let Some(item) = inline.items.get(state.at) {
                    state.at += 1;
                    state.boxes.push(None);
                    let (kid, space) = match item {
                        Item::Aside(kid) if contents.get(*kid).style.is_out_of_flow() => continue,
                        Item::Atomic(kid) | Item::Aside(kid) => {
                            let fits = true;
                            (
                                kid,
                                Space {
                                    fits,
                                    ..state.inner
                                },
                            )
                        }
                        Item::Block(kid) => (kid, state.space_of(contents.get(*kid))),
                        _ => continue,
                    };
                    run.stack.push(Frame::Layout(layout));
                    self.lay(run, *kid, space);
                    return;
                }
                let Poll::Ready(measured) =
                    self.measured(layout.id, inline, &node.text, faces, work)
                else {
                    run.stack.push(Frame::Layout(layout));
                    return;
                };
                let corner = [state.edges[LEFT], state.edges[TOP]];
                loop {
                    let breaker = Breaker {
                        inline,
                        measured: &measured,
                        style: &node.text,
                        width: state.inner.width,
                        corner,
                        boxes: &state.boxes,
                        ellipsis: node.style.ellipsis.as_ref(),
                        cuts_middle: node.style.cuts_middle,
                    };
                    let (floats, lines) = (&mut state.floats, &mut state.lines);
                    let item = match breaker.step(faces, floats, lines, work) {
                        Poll::Ready(Some(item)) => item,
                        Poll::Ready(None) => break,
                        Poll::Pending => {
                            run.stack.push(Frame::Layout(layout));
                            return;
                        }
                    };
                    let Boxed { fragment, .. } =
                        state.boxes[item].clone().expect("it is laid out first");
                    let tried = state.tried.take();
                    let from = corner[1] + state.lines.height();
                    let (Item::Atomic(id) | Item::Aside(id) | Item::Block(id)) =
                        &inline.items[item]
                    else {
                        unreachable!("only a box asks for its place");
                    };
                    let own = contents.get(*id);
                    // The lines before a block are known by now, and with them how many it has yet.
                    let clamp = state.clamp_of(own);
                    let is_block = matches!(inline.items[item], Item::Block(_));
                    if is_block && fragment.clamp.map(|[given, _]| given) != clamp {
                        let space = state.space_of(own);
                        run.stack.push(Frame::Layout(layout));
                        self.lay(run, *id, space);
                        return;
                    }
                    match state.stands(own, &fragment, Some(from), tried) {
                        Stands::There(at) => {
                            state.floats.take(&fragment.floats, at);
                            state.lines.put([at[0] - corner[0], at[1] - corner[1]]);
                        }
                        Stands::Again(tried) => {
                            let Item::Block(kid) = &inline.items[item] else {
                                unreachable!("only a block asks for its place");
                            };
                            let space = self.space_at(state, own, &fragment, tried);
                            state.tried = Some(tried);
                            run.stack.push(Frame::Layout(layout));
                            self.lay(run, *kid, space);
                            return;
                        }
                    }
                }
                let mut broken = state.lines.done();
                broken.height += state.break_lines(&mut broken.lines, corner, node.text.kept);
                let mut corner = corner;
                if node.field.as_ref().is_some_and(|field| field.is_middle) {
                    let around = state.edges[TOP] + state.edges[BOTTOM] + state.bars[1];
                    let height = state.outer_height(layout.space, broken.height + around) - around;
                    corner[1] += (height - broken.height).or_zero().half();
                }
                for line in &mut broken.lines {
                    if let Some(ellipsis) = &mut line.ellipsis {
                        ellipsis.left += corner[0];
                    }
                    line.top += corner[1];
                    line.baseline += corner[1];
                    line.shown = line.shown.map(|ends| ends.map(|end| end + corner[0]));
                    for piece in &mut line.pieces {
                        piece.at[0] += corner[0];
                        piece.at[1] += corner[1];
                    }
                }
                let last = inline.items.last();
                if let Some(Item::Aside(marker)) = last
                    && contents.get(*marker).style.is_marker
                {
                    let kid = state.boxes.last().and_then(Option::as_ref);
                    let kid = kid.expect("it is laid out").fragment.clone();
                    let start = beside(contents.get(*marker), faces, kid.size[0]);
                    let item = inline.items.len() as u32 - 1;
                    broken.height += state.beside_lines(&mut broken.lines, item, &kid, start);
                }
                let shifts = shifts(contents, inline, state.inner);
                for line in &mut broken.lines {
                    let mut span: Option<[LayoutUnit; 2]> = None;
                    for piece in &mut line.pieces {
                        let kid = state.boxes[piece.item as usize].as_ref();
                        let kid = kid.filter(|_| matches!(piece.shows, Shows::Box(_)));
                        // The margins of a box in a line are in the line, but not those of a float.
                        let in_line = kid.filter(|kid| !kid.style.is_floating());
                        let margins = in_line.map_or([LayoutUnit::ZERO; 2], |kid| {
                            [RIGHT, BOTTOM].map(|side| margin(&kid.style, side, state.inner.width))
                        });
                        let size = [0, 1].map(|axis: usize| piece.size[axis] + margins[axis]);
                        // Where it is without what hangs behind the end of the line.
                        let ends = [piece.at[0], piece.at[0] + size[0]];
                        let shown = line.shown.filter(|_| kid.is_none());
                        let shown = shown.map_or(ends, |[start, end]| {
                            ends.map(|side| side.min(end).max(start))
                        });
                        let before = in_line.map_or(LayoutUnit::ZERO, |kid| {
                            margin(&kid.style, LEFT, state.inner.width)
                        });
                        let goes = [shown[0] - before, shown[1]];
                        if !kid.is_some_and(|kid| kid.style.is_floating() || kid.style.is_marker) {
                            let own = [piece.at[0] - before, piece.at[0] + size[0]];
                            let with =
                                |was: [LayoutUnit; 2]| [was[0].min(own[0]), was[1].max(own[1])];
                            span = Some(span.map_or(own, with));
                        }
                        if let Some(by) = shifts.get(piece.item as usize) {
                            piece.at = [piece.at[0] + by[0], piece.at[1] + by[1]];
                        }
                        let is_there = shown[0] < shown[1] && !size[1].is_zero();
                        let whole = is_there.then(|| Extent {
                            from: [shown[0] - ends[0], LayoutUnit::ZERO],
                            to: [shown[1] - ends[0], size[1]],
                        });
                        let own = kid.and_then(|kid| kid.fragment.extent());
                        let is_moved = kid.is_some_and(|kid| kid.fragment.moved.is_some());
                        for extent in [own, whole.filter(|_| !is_moved)] {
                            state.reaches(piece.at, extent);
                        }
                        state.goes(goes);
                    }
                    line.span = span.unwrap_or_default();
                }
                for line in broken.lines.iter().filter(|line| {
                    let is_wide = |piece: &Piece| !piece.size[0].is_zero();
                    line.pieces.iter().any(is_wide)
                }) {
                    state.reach.to[1] = state.reach.to[1].max(line.top + line.height);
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
        // Where nothing is behind the last line that is seen, none was to be cut.
        let clamp = state.lines.clamp;
        let is_cut = clamp.is_some_and(|clamp| clamp.end.is_some() && clamp.left == 0);
        if node.style.clamp.is_some() && is_cut {
            (layout.is_uncut, layout.state) = (true, None);
            run.stack.push(Frame::Layout(layout));
            return;
        }
        let given = layout.space.clamp;
        fragment.clamp = given.map(|given| [given, clamp.map_or(given, |clamp| clamp.left)]);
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
        let around = fragment.port(&style);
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
                        scrolls: style.scrolls() && !loose.is_fixed,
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
            .push(Frame::Place(Box::new(Placing::new(waits, fixed, false))));
    }

    /// A box is done, unless what is in it goes over an edge that has a scroll bar then.
    fn finish(&mut self, run: &mut Run, mut layout: Box<Layout>, mut fragment: Fragment) {
        let state = layout.state.as_ref().expect("it was laid out");
        let style = state.style.clone();
        // css-overflow-3 §2.3 "unreachable scrollable overflow region": what is in front of where its content begins.
        let turned = turned(&style, state.is_rtl);
        let [start, size] = fragment.port(&style);
        if let Some(inside) = &mut fragment.inside {
            for axis in 0..2 {
                match turned[axis] {
                    true => inside.to[axis] = start[axis] + size[axis],
                    false => inside.from[axis] = start[axis],
                }
            }
        }
        if style.scrolls() {
            let ([start, size], area) = (fragment.port(&style), fragment.area(&style));
            let is_over = [0, 1].map(|axis: usize| {
                debug_assert!(area.from[axis] <= start[axis], "the port is in it");
                let is_new = is_more(area.to[axis] - area.from[axis], size[axis]);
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
            if style.overflow[axis] != Overflow::Visible || style.is_alone {
                (fragment.reach.from[axis], fragment.reach.to[axis]) = Default::default();
            }
        }
        if style.skips {
            fragment.inside = None;
        }
        fragment.grown = layout.grown;
        let moves = style.moves.as_ref();
        fragment.moved = moves.map(|moves| moves.extent(fragment.size, fragment.whole()));
        let id = self.keep(fragment);
        self.put((layout.id, layout.space), id);
        run.done = Some(id);
    }

    /// The box has this fragment in the space from now on.
    fn put(&mut self, (of, space): (BoxId, Space), id: FragmentId) {
        let space = Space {
            height: space.height.filter(|_| self.get(id).asks_height),
            ..space
        };
        self.numbers.insert((of, space), id);
    }

    pub(crate) fn keep(&mut self, fragment: Fragment) -> FragmentId {
        self.fragments.push(Arc::new(fragment));
        FragmentId(self.fragments.len() as u32 - 1)
    }

    /// The state of a box before its first child, or none where its width goes by its content's, which is found first.
    fn begun(
        &mut self,
        run: &mut Run,
        contents: &Contents,
        id: BoxId,
        space: Space,
        (is_over, is_uncut): ([bool; 2], bool),
    ) -> Option<State> {
        let node = contents.get(id);
        let style = left(&node.style, space);
        let own = &style;
        let style: &BoxStyle = &style;
        let edges = edges(style, space.whole());
        let bars = bars(style.overflow, &style.bars, is_over);
        let across = edges[LEFT] + edges[RIGHT];
        let margins = margin(style, LEFT, space.width) + margin(style, RIGHT, space.width);
        let rest = (space.width - margins - space.taken).max(across);
        let is_content =
            |size: &Size| matches!(size, Size::MinContent | Size::MaxContent | Size::FitContent);
        let is_replaced = matches!(node.content, Content::Replaced(..));
        let is_loose = matches!(space.sets[1], Set::Loose(_));
        let is_open = !matches!(style.size[0], Size::Of(_) | Size::Stretch) && !is_replaced;
        let height = height_of(style, space, &edges).filter(|_| !is_loose);
        let by_ratio = height
            .filter(|_| is_open)
            .and_then(|height| form::by_ratio(style, &edges, 0, height));
        let holds = by_ratio.is_some() && form::holds_content(style, 0);
        // A field is as wide as it is by itself, be it a block or not.
        // And a table as wide as its columns: CSS 2 §17.5.2.
        let is_table = matches!(node.content, Content::Table(_));
        let fits = space.fits || node.field.is_some() || is_table && !space.is_item;
        let asks = fits && by_ratio.is_none() && style.size[0] == Size::Auto
            || holds
            || is_table
            || [&style.size[0], &style.least[0], &style.most[0]]
                .into_iter()
                .any(is_content);
        let content = match asks && !is_replaced {
            true => self.widths(run, id)?,
            false => [LayoutUnit::ZERO; 2],
        };
        // What a fieldset has of its content box is with the bars that are always there.
        let bar = style.inside.as_ref().map_or(bars[0], |inside| {
            let is_auto = inside.overflow[1] == Overflow::Auto && !inside.bars.is_stable;
            let is_new = is_over[1] && is_auto;
            inside.bars.wide[0].of_many(u32::from(is_new))
        });
        let content = content.map(|width| width + across + bar);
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
        let width = match space.sets[0] {
            // A cell is no wider for its paddings, nor as in Chrome 159 a subgrid.
            Set::To(width) if style.part() == Some(Part::Cell) => width,
            Set::To(width) if space.given[0] != GivenId::default() => width,
            _ if is_table => width.max(content[0]),
            _ => width,
        };
        let is_shut = is_shut(style, space);
        let floats = match space.beside {
            BesideId::NONE => Floats::default(),
            BesideId(id) => {
                let to = (space.justify, space.is_rtl);
                let left = left_of(style, width, space.width, to);
                Floats::new(&self.beside[id as usize - 1], [-left, LayoutUnit::ZERO])
            }
        };
        let before = margin(style, TOP, space.width);
        let is_said = matches!(style.size[1], Size::Of(_));
        let passes = !is_said
            && (style.is_anonymous
                || space.is_quirky && !style.is_out_of_flow() && style.inner == Inner::Flow);
        // As in Chrome 159 none are counted in columns.
        let clamp = match style.clamp {
            _ if style.columns.is_some() => None,
            Some(lines) => (!is_uncut).then_some(lines as i32),
            None => space.clamp.filter(|_| !is_context(style)),
        };
        let mut state = State {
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
                is_rtl: node.text.is_rtl,
                is_item: false,
                sets: [Set::Own; 2],
                justify: None,
                beside: BesideId::NONE,
                taken: LayoutUnit::ZERO,
                above: LayoutUnit::ZERO,
                more: [LayoutUnit::ZERO; 2],
                page: None,
                clamp: None,
                given: [GivenId::default(); 2],
            },
            at: 0,
            down: edges[TOP],
            open: Strut::default(),
            before: Strut::of(before),
            is_through: !is_shut && edges[TOP].is_zero(),
            is_cleared: false,
            kids: Vec::new(),
            numbers: Vec::new(),
            floats,
            broken: Broken::new(space.page),
            asked: space,
            justify: node.style.justify_items,
            standing: node.style.standing.filter(|_| {
                let is_block = matches!(
                    node.content,
                    Content::Blocks(_) | Content::Lines(_) | Content::Columns(_)
                );
                let is_cell = style.part() == Some(Part::Cell);
                is_block && !is_cell && node.field.is_none() && space.page.is_none()
            }),
            divides: node.text.divides,
            align: node.text.aligns[0],
            tried: None,
            lines: Breaking::counting(clamp),
            loose: Vec::new(),
            held: Vec::new(),
            reach: Extent::default(),
            first: Extent::NONE.from,
            boxes: Vec::new(),
            baselines: [None; 2],
            bars,
            is_gutter: style.overflow[1] != Overflow::Scroll && !is_over[1],
            across: [LayoutUnit::MAX, LayoutUnit::ZERO],
            end: None,
            start: None,
            frame: None,
            gap: None,
            slots: None,
            settled: None,
            drawn: None,
            passes,
            is_rtl: node.text.is_rtl,
        };
        state.edges[TOP] += space.above;
        state.down += space.above;
        if state.is_rtl {
            // The bar is between the border and what is in the box.
            state.edges[LEFT] += bars[0];
        }
        Some(state)
    }

    /// ListBoxItemBlockSize: how high the highest item in these boxes is.
    fn highest_row(
        &self,
        contents: &Contents,
        mut left: Vec<(BoxId, Option<FragmentId>)>,
        work: &mut Work,
    ) -> Option<LayoutUnit> {
        let mut highest = None;
        while let Some((id, of)) = left.pop() {
            work.charge(1);
            let (node, Some(fragment)) = (contents.get(id), of.map(|of| self.get(of))) else {
                continue;
            };
            if node.style.is_row {
                highest = highest.max(Some(fragment.size[1]));
            }
            if let (Content::Blocks(kids), Parts::Blocks(all)) = (&node.content, &fragment.parts) {
                left.extend(kids.iter().copied().zip(all.iter().map(|kid| kid.1)));
            }
        }
        highest
    }

    /// One step of finding the widths of what is in a box.
    fn measure(
        &mut self,
        run: &mut Run,
        contents: &Contents,
        mut measure: Measure,
        (faces, work): (&mut dyn Faces, &mut Work),
    ) {
        let node = contents.get(measure.id);
        if let Some(width) = node.style.contained[0] {
            self.widths.insert(measure.id, [width; 2]);
            return;
        }
        let wide = node.field.as_ref().map(|field| &field.wide);
        if let Some(&Wide::Columns(columns)) = wide {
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
                node.style.bars.wide[0]
            } else {
                LayoutUnit::ZERO
            };
            self.widths.insert(measure.id, [width + bar; 2]);
            return;
        }
        if let Some(&Wide::File {
            least,
            label,
            button,
        }) = wide
        {
            let mut waits = Vec::new();
            let texts = [least, label].map(|id| self.wanted_widths(&mut waits, id));
            let button = button.map(|id| {
                // As in Chrome 159 by what is in it, whatever width and margins the page gives it.
                let style = &contents.get(id).style;
                let edges = edges(style, [LayoutUnit::ZERO; 2]);
                let own = self.wanted_widths(&mut waits, id);
                own.map(|own| own[1] + edges[LEFT] + edges[RIGHT] + LayoutUnit::whole(4))
            });
            if !waits.is_empty() {
                run.stack.push(Frame::Measure(measure));
                run.stack.extend(waits);
                return;
            }
            let [least, label] = texts.map(|own| own.expect("nothing waits")[1]);
            let button = button.flatten().unwrap_or(LayoutUnit::ZERO);
            let width = LayoutUnit::of(least.max(label + button).float().ceil());
            self.widths.insert(measure.id, [width; 2]);
            return;
        }
        if let Some(Wide::Row(all, more)) = wide {
            let mut waits = Vec::new();
            let each = all.iter().map(|id| self.wanted_widths(&mut waits, *id));
            let each: Vec<_> = each.flatten().collect();
            if !waits.is_empty() {
                run.stack.push(Frame::Measure(measure));
                run.stack.extend(waits);
                return;
            }
            let width = each.iter().fold(*more, |sum, own| sum + own[1]);
            let width = LayoutUnit::of(width.float().ceil());
            self.widths.insert(measure.id, [width; 2]);
            return;
        }
        let widest = wide.and_then(|wide| match wide {
            Wide::As(id) => Some(*id),
            _ => None,
        });
        match &node.content {
            Content::Replaced(natural, _) => {
                let width = natural.size[0].unwrap_or(node.style.unsaid(0));
                measure.found = [width; 2];
            }
            Content::Table(table) => match self.table_widths(contents, measure.id, table) {
                Ok(found) => measure.found = found,
                Err(waits) => {
                    run.stack.push(Frame::Measure(measure));
                    run.stack.extend(waits);
                    return;
                }
            },
            Content::Part(_) => unreachable!("the table measures its parts"),
            Content::Later(_) => unreachable!("a container is as wide as if it were empty"),
            Content::Columns(kids) => match self.column_widths(contents, measure.id, kids) {
                Ok(found) => measure.found = found,
                Err(waits) => {
                    run.stack.push(Frame::Measure(measure));
                    run.stack.extend(waits);
                    return;
                }
            },
            Content::Fieldset(kids) => match self.fieldset_widths(contents, kids) {
                Ok(found) => measure.found = found,
                Err(waits) => {
                    run.stack.push(Frame::Measure(measure));
                    run.stack.extend(waits);
                    return;
                }
            },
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
                    let style = &contents.get(*kid).style;
                    if !style.is_out_of_flow() && !style.is_marker {
                        let place = run.stack.len();
                        let widths = self.contribution(&mut run.stack, contents, *kid);
                        let Some(widths) = widths else {
                            run.stack.insert(place, Frame::Measure(measure));
                            return;
                        };
                        let is_whole = is_context(style)
                            || matches!(contents.get(*kid).content, Content::Replaced(..));
                        measure.take(style, is_whole, widths);
                    }
                    measure.at += 1;
                }
            }
            Content::Lines(inline) => {
                while let Some(item) = inline.items.get(measure.at) {
                    let kid = match item {
                        Item::Atomic(kid) | Item::Block(kid) => Some(*kid),
                        Item::Aside(kid) if contents.get(*kid).style.is_floating() => Some(*kid),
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
                let Poll::Ready(measured) =
                    self.measured(measure.id, inline, &node.text, faces, work)
                else {
                    run.stack.push(Frame::Measure(measure));
                    return;
                };
                let clear = |item: usize| match &inline.items[item] {
                    Item::Aside(kid) => contents.get(*kid).style.clear,
                    _ => [false; 2],
                };
                let boxes = &measure.boxes;
                measure.found = intrinsic(inline, &measured, &node.text, boxes, &clear);
            }
        }
        // MenuListIntrinsicInlineSize: whole pixels for the text of a select.
        if widest.is_some() {
            measure.found = measure
                .found
                .map(|width| LayoutUnit::of(width.float().ceil()));
        }
        self.widths.insert(measure.id, measure.found);
    }

    /// css-sizing-3 §5.2: how wide a box is with its margins to one that measures what is in it, or none where that is found first.
    ///
    /// Residual. Not covered: a picture whose height is a share of a grid item that is stretched, by which Chrome 159 measures the item again
    /// once its row is known. The next diff builds: a second measure of an item with the height of its row. Absence shows as: a centred item
    /// that is wider than the picture in it with `height: 50%`.
    pub(crate) fn contribution(
        &self,
        waits: &mut Vec<Frame>,
        contents: &Contents,
        id: BoxId,
    ) -> Option<Point> {
        let node = contents.get(id);
        let style = &node.style;
        let zero = LayoutUnit::ZERO;
        let edges = edges(style, [zero; 2]);
        let across = edges[LEFT] + edges[RIGHT];
        let bar = bars(style.overflow, &style.bars, [false; 2])[0];
        let margins = margin(style, LEFT, zero) + margin(style, RIGHT, zero);
        let fixed = |size: &Size| match size {
            Size::Of(length) if !length.asks() => Some(bordered(style, length.get(zero), across)),
            _ => None,
        };
        let mut further = [None; 2];
        let own = match (fixed(&style.size[0]), &node.content) {
            // A table is as wide as its columns at least.
            (Some(width), Content::Table(_)) => {
                let own = self.wanted_widths(waits, id)?;
                [width.max(own[0] + across); 2]
            }
            (Some(width), _) => [width; 2],
            (None, Content::Replaced(natural, _)) => {
                let space = Space::open(zero);
                let [width, _] = replaced_size(style, *natural, (space, None), &edges);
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
        let own = match is_share && matches!(node.content, Content::Replaced(..)) {
            true => [across, own[1]],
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

/// CSS 2 §10.3.2 and §10.6.2, and §10.4 for the least and the greatest: the border box of what shows something of its own. `width`: what
/// shares are of, or none for a box around it that goes by what this gives. css-sizing-3 §5.2.1 Intrinsic Contributions of Percentage-Sized
/// Boxes: they say nothing there.
pub(crate) fn replaced_size(
    style: &BoxStyle,
    natural: Natural,
    (space, width): (Space, Option<LayoutUnit>),
    edges: &Sides<LayoutUnit>,
) -> Point {
    let natural = match style.contained {
        [None, None] => natural,
        own => Natural {
            size: [0, 1].map(|axis: usize| own[axis].or(natural.size[axis])),
            ratio: None,
            ..natural
        },
    };
    let around = [edges[LEFT] + edges[RIGHT], edges[TOP] + edges[BOTTOM]];
    let inner = |size: LayoutUnit, axis: usize| (size - around[axis]).or_zero();
    let width_is_known = width.is_some();
    let across = |size: &Size| match size {
        Size::Of(length) => {
            let of = width.or((!length.asks()).then_some(LayoutUnit::ZERO))?;
            Some(inner(bordered(style, length.get(of), around[0]), 0))
        }
        Size::Stretch => Some(inner(width?, 0)),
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
            [width, within(height.unwrap_or(style.unsaid(1)), 1)]
        }
        [None, Some(height)] => {
            let height = within(height, 1);
            let width = by_height(height).or(natural.size[0]);
            [within(width.unwrap_or(style.unsaid(0)), 0), height]
        }
        [None, None] => {
            // CSS 2 §10.3.2: one that has a form and no size is as wide as a block would be. In Chrome 159 one whose share says nothing is not.
            let is_auto = !matches!(style.size[0], Size::Of(_));
            let fills = is_auto && natural.ratio.is_some() && natural.size == [None; 2];
            let margins = margin(style, LEFT, space.width) + margin(style, RIGHT, space.width);
            let width = match fills {
                true => (space.width - margins - around[0]).or_zero(),
                false => natural.size[0]
                    .or(natural.size[1].and_then(by_height))
                    .unwrap_or(style.unsaid(0)),
            };
            let height = natural.size[1].filter(|_| !is_said).or(by_width(width));
            let height = height.unwrap_or(style.unsaid(1));
            // The size that keeps its form as far as both ends let it.
            let mut size = [within(width, 0), height];
            if size[0] != width
                && let Some(down) = by_width(size[0])
            {
                // Chrome 159 has the width go by the height that it gives, but for the box around it.
                let across = by_height(down).filter(|_| width_is_known);
                size = [across.map_or(size[0], |width| within(width, 0)), down];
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
    let size = replaced_size(style, natural, (space, Some(space.width)), &state.edges);
    Fragment {
        size,
        parts: Parts::Blocks(Vec::new()),
        bars: [LayoutUnit::ZERO; 2],
        is_gutter: false,
        is_bar_left: false,
        reach: Extent::default(),
        moved: None,
        inside: None,
        padding: padding(style, space.whole()),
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
        frame: None,
        gap: None,
        slots: None,
        seen: Vec::new(),
        is_replaced: true,
        grown: None,
        floats: Vec::new(),
        cut: None,
        broke: Broke::default(),
        clamp: None,
    }
}

/// Whether what is in a box asks for a scroll bar, by whole pixels, as Chrome 159 has it.
fn is_more(whole: LayoutUnit, size: LayoutUnit) -> bool {
    whole.round() > size.round()
}

/// The widths and heights of scroll bars by what of the box is over its edge, across and down: that at its right scrolls down.
pub(crate) fn bars(overflow: [Overflow; 2], bars: &Bars, is_over: [bool; 2]) -> Point {
    [1, 0].map(|axis: usize| match overflow[axis] {
        Overflow::Scroll => bars.wide[1 - axis],
        Overflow::Auto if is_over[axis] => bars.wide[1 - axis],
        Overflow::Auto | Overflow::Hidden if axis == 1 && bars.is_stable => bars.wide[0],
        _ => LayoutUnit::ZERO,
    })
}

/// Which axes of a box end where they begin for others, at the left and the top: css-flexbox-1 §5.1 has the main one of a container go by
/// its direction.
fn turned(style: &BoxStyle, is_rtl: bool) -> [bool; 2] {
    match &style.flex {
        Some(flex) if flex.is_column => [is_rtl, flex.is_reversed],
        Some(flex) => [is_rtl != flex.is_reversed, false],
        None => [is_rtl, false],
    }
}

/// CSS 2 §10.3.3: how far a block stands from the left, where margins that are `auto` share what is left over, and the margin at the end
/// gives way where the sum is another. `to`: as `left_in` has it.
pub fn left_of(
    style: &BoxStyle,
    width: LayoutUnit,
    whole: LayoutUnit,
    to: (Option<Aligned>, bool),
) -> LayoutUnit {
    let rest = (whole - width).or_zero();
    let margins = [LEFT, RIGHT].map(|side| style.margin[side].as_ref().map(|of| of.get(whole)));
    match margins {
        [Some(left), Some(right)] => left + left_in(whole - width - left - right, to),
        [None, None] if !to.1 || !rest.is_zero() => rest.half(),
        [Some(left), None] if !to.1 || left <= rest => left,
        [_, right] if to.1 => whole - width - right.unwrap_or_default(),
        [_, right] => (rest - right.unwrap_or_default()).or_zero(),
    }
}

/// How far from the left what leaves so much of a width stands, by its alignment and by where the text around it begins.
fn left_in(rest: LayoutUnit, (justify, is_rtl): (Option<Aligned>, bool)) -> LayoutUnit {
    let (align, is_safe) = justify.unwrap_or((Align::Start, false));
    let is_end = match align {
        _ if is_safe && rest < LayoutUnit::ZERO => is_rtl,
        Align::Center => return rest.half(),
        Align::Left => false,
        Align::Right => true,
        Align::End | Align::FlexEnd => !is_rtl,
        _ => is_rtl,
    };
    if is_end { rest } else { LayoutUnit::ZERO }
}

impl State {
    /// css-align-3 §6.1 Inline/Main-Axis Alignment: the justify-self property, of a block among others, and HTML §15.3.3 "align descendants"
    /// where nothing says so. None: `normal`.
    fn justified(&self, node: &BoxNode) -> Option<Aligned> {
        let style: &BoxStyle = &node.style;
        if style.is_floating() || style.is_marker || style.is_anonymous {
            return None;
        }
        let own = style.item.justify.or(self.justify);
        if let Some((align, is_safe)) = own.filter(|(align, _)| *align != Align::Normal) {
            return Some((align.of_item(0, node.text.is_rtl), is_safe));
        }
        let align = match self.align {
            _ if !self.divides => return None,
            TextAlign::Left => Align::Left,
            TextAlign::Right => Align::Right,
            _ => Align::Center,
        };
        Some((align, true))
    }

    /// What a child of its flow is laid out in, before floats are beside it.
    fn space_of(&self, node: &BoxNode) -> Space {
        let style: &BoxStyle = &node.style;
        let justify = self.justified(node);
        let own = style.item.justify.or(self.justify);
        let is_said = justify.is_some() && own.is_some_and(|(align, _)| align != Align::Normal);
        let is_stretched = matches!(justify, Some((Align::Stretch, _)));
        let mut sets = [Set::Own; 2];
        if is_stretched && matches!(node.content, Content::Table(_)) && style.size[0] == Size::Auto
        {
            let whole = self.inner.width;
            let margins = margin(style, LEFT, whole) + margin(style, RIGHT, whole);
            sets[0] = Set::To((whole - margins).or_zero());
        }
        Space {
            fits: style.is_floating() || style.is_marker || is_said && !is_stretched,
            sets,
            justify,
            clamp: self.clamp_of(node),
            ..self.inner
        }
    }

    /// How many lines of `-webkit-line-clamp` are left for a child. None are counted in one that begins a context of its own.
    fn clamp_of(&self, node: &BoxNode) -> Option<i32> {
        let clamp = self.lines.clamp.filter(|_| !is_context(&node.style));
        clamp.map(|clamp| clamp.left)
    }

    /// A child stands there as the last one so far, with the lines in it.
    fn count(&mut self, kid: &Fragment) {
        let Some(clamp) = &mut self.lines.clamp else {
            return;
        };
        let left = kid.clamp.map_or(clamp.left, |[_, left]| left);
        // Something without a line is behind the last one too.
        let is_behind = (clamp.left, left) == (0, 0);
        clamp.goes(if is_behind { -1 } else { left }, self.down);
    }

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
        self.reach.to[1] += shift;
        (self.down, self.end) = (self.edges[TOP] + content, Some(self.down));
        self.is_through = false;
    }

    /// Where a child's upper border is with its margins like this, before floats have it go further down.
    fn below(&self, before: Strut) -> LayoutUnit {
        match self.is_through {
            // Nothing stands between the box's own margin and the child's.
            true => self.down,
            false => self.down + self.open.with(before).sum(),
        }
    }

    /// From where to where the border box of a child may go that no float is to overlap. In Chrome 159 one beside a float does not go out
    /// of the box around it by its margins.
    fn room(&self, style: &BoxStyle, top: LayoutUnit, height: LayoutUnit) -> [LayoutUnit; 2] {
        let whole = self.inner.width;
        let within = [self.edges[LEFT], self.edges[LEFT] + whole];
        let own = [
            within[0] + margin(style, LEFT, whole),
            within[1] - margin(style, RIGHT, whole),
        ];
        match self.floats.room(top, top + height, within) {
            room if room == within => own,
            [left, right] => [left.max(own[0]), right.min(own[1])],
        }
    }

    /// Whether a child with this fragment has its place, beside or below floats. `from`: where the line begins that it is in, if it is in
    /// one. The first fragment is one without floats, whose margins say where the child is laid out among them.
    fn stands(
        &self,
        node: &BoxNode,
        kid: &Fragment,
        from: Option<LayoutUnit>,
        tried: Option<Tried>,
    ) -> Stands {
        let (style, whole): (&BoxStyle, _) = (&node.style, self.inner.width);
        let to = (self.justified(node), self.is_rtl);
        let left = self.edges[LEFT] + left_of(style, kid.size[0], whole, to);
        if style.is_floating() {
            return Stands::There([left, self.below(Strut::default())]);
        }
        let top = match from {
            Some(from) => from + kid.before.sum(),
            None => self.below(kid.before),
        };
        // §9.5.2 `clear`.
        let cleared = self.floats.below(style.clear);
        let top = cleared.map_or(top, |end| end.max(top));
        if self.floats.is_empty() {
            return Stands::There([left, top]);
        }
        if !is_whole(style, kid) {
            return match tried {
                Some(tried) if tried.is_again || tried.top == top => {
                    Stands::There([left, tried.top])
                }
                None if !self.floats.is_over(top) => Stands::There([left, top]),
                _ => Stands::Again(Tried {
                    top,
                    taken: LayoutUnit::ZERO,
                    is_again: tried.is_some(),
                }),
            };
        }
        let goes_around = !kid.is_replaced && matches!(style.size[0], Size::Auto | Size::Stretch);
        let width = |[left, right]: [LayoutUnit; 2]| (right - left).or_zero();
        let usual = whole - margin(style, LEFT, whole) - margin(style, RIGHT, whole);
        let taken = |top: LayoutUnit, height: LayoutUnit| match goes_around {
            true => usual - width(self.room(style, top, height)),
            false => LayoutUnit::ZERO,
        };
        let now = tried.unwrap_or(Tried {
            top,
            taken: LayoutUnit::ZERO,
            is_again: false,
        });
        let first = taken(now.top, LayoutUnit::ZERO);
        if now.taken < first {
            return Stands::Again(Tried {
                taken: first,
                ..now
            });
        }
        let room = self.room(style, now.top, kid.size[1]);
        // Chrome 159 takes a room without a width as well, but for what has a margin there, and where a float begins below and a margin goes
        // out of the box around or the floats at both sides overlap.
        let margins = [LEFT, RIGHT].map(|side| margin(style, side, whole));
        let is_room = width(room) > LayoutUnit::ZERO || {
            let within = [self.edges[LEFT], self.edges[LEFT] + whole];
            let bottom = now.top + kid.size[1];
            let [left, right] = self.floats.room(now.top, bottom, within);
            let has_margin = left < within[0] + margins[0] || right > within[1] - margins[1];
            let goes_out = margins.iter().any(|margin| *margin < LayoutUnit::ZERO);
            !has_margin && !(self.floats.begins_below(now.top) && (goes_out || right < left))
        };
        if is_room && kid.size[0] <= width(room) {
            let rest = width(room) - kid.size[0];
            let left = match (&style.margin[LEFT], &style.margin[RIGHT]) {
                (None, None) => room[0] + rest.half(),
                (None, Some(_)) => room[0] + rest,
                (Some(_), Some(_)) => room[0] + left_in(rest, to),
                _ => room[0],
            };
            return Stands::There([left, now.top]);
        }
        let narrower = taken(now.top, kid.size[1]);
        if now.taken < narrower {
            return Stands::Again(Tried {
                taken: narrower,
                ..now
            });
        }
        match self.floats.next(now.top) {
            Some(top) => {
                let tried = Tried {
                    top,
                    taken: taken(top, LayoutUnit::ZERO),
                    is_again: true,
                };
                Stands::Again(tried)
            }
            None => Stands::There([left, now.top]),
        }
    }

    /// CSS 2 §9.5.1 Positioning the float: puts it there, or says for which columns it is to be laid
    /// out first.
    fn float(
        &mut self,
        node: &BoxNode,
        id: FragmentId,
        kid: &Fragment,
        from: LayoutUnit,
    ) -> Option<Page> {
        let (style, size): (&BoxStyle, Point) = (&node.style, kid.size);
        let whole = self.inner.width;
        let margins = [TOP, RIGHT, BOTTOM, LEFT].map(|side| margin(style, side, whole));
        let below = self.floats.below(style.clear);
        let from = below.map_or(from, |end| end.max(from));
        let size = [
            size[0] + margins[LEFT] + margins[RIGHT],
            size[1] + margins[TOP] + margins[BOTTOM],
        ];
        let within = [self.edges[LEFT], self.edges[LEFT] + whole];
        let is_right = style.float == Side::Right;
        let before = self.floats.clone();
        let mut at = self.floats.put(is_right, size, from, within);
        let would = at[1] + margins[TOP];
        let ends = [self.edges[TOP], self.down, margins[TOP]];
        let (top, page) = self.broken.float(node, kid, would, ends);
        if page.is_some() {
            self.floats = before;
            return page;
        }
        if top != would {
            self.floats = before;
            at = self.floats.put(is_right, size, top - margins[TOP], within);
        }
        self.goes([at[0], at[0] + size[0]]);
        let at = [at[0] + margins[LEFT], at[1] + margins[TOP]];
        let at = shifted(style, at, self.inner);
        let step = self.kids.len() as u32;
        let loose = kid.loose.iter();
        self.loose.extend(loose.map(|loose| loose.within(step, at)));
        self.reaches(at, kid.extent());
        self.kids.push((at, Some(id)));
        None
    }

    /// Puts a child where it stands: CSS 2 §8.3.1 Collapsing margins.
    fn place(
        &mut self,
        node: &BoxNode,
        id: FragmentId,
        kid: &Fragment,
        [left, top]: Point,
        broken: Option<LayoutUnit>,
    ) {
        let style: &BoxStyle = &node.style;
        let whole = self.inner.width;
        let loose = kid.loose.iter();
        if let Some(end) = broken {
            // css-break-3 §5.2: the margins that a break is in end there.
            self.is_through = false;
            (self.down, self.open) = (end, kid.behind);
        } else if top != self.below(kid.before) {
            // It is pushed below floats, which parts its margin from those before.
            self.is_through = false;
            self.is_cleared = true;
            (self.down, self.open) = match kid.is_through {
                true => (top - kid.before.sum(), kid.before.with(kid.behind)),
                false => (top + kid.size[1], kid.behind),
            };
        } else if self.is_through {
            self.before = self.before.with(kid.before);
            if kid.is_through {
                self.before = self.before.with(kid.behind);
            } else {
                self.is_through = false;
                self.down += kid.size[1];
                self.open = kid.behind;
            }
        } else {
            self.open = self.open.with(kid.before);
            if kid.is_through {
                self.open = self.open.with(kid.behind);
            } else {
                self.down = top + kid.size[1];
                self.open = kid.behind;
            }
        }
        self.is_cleared &= kid.is_through;
        self.floats.take(&kid.floats, [left, top]);
        let end = left + kid.size[0] + margin(style, RIGHT, whole);
        self.goes([left - margin(style, LEFT, whole), end]);
        let at = shifted(style, [left, top], self.inner);
        let [first, last] = kid.baselines.map(|of| of.map(|baseline| top + baseline));
        // CSS 2 §10.8.1 has an inline-block go by its last line box, which Chrome 159 seeks in no table, and has at the lower margin edge of
        // a block that scrolls. Of a flex or a grid container the first baseline counts.
        let last = match style.inner {
            Inner::Table => None,
            Inner::Flex | Inner::Grid => first,
            Inner::Flow | Inner::FlowRoot if style.scrolls() && style.source.is_none() => {
                Some(top + kid.size[1] + margin(style, BOTTOM, whole))
            }
            _ => last,
        };
        self.baselines = [self.baselines[0].or(first), last.or(self.baselines[1])];
        self.reaches(at, kid.extent());
        let step = self.kids.len() as u32;
        self.loose.extend(loose.map(|loose| loose.within(step, at)));
        self.kids.push((at, Some(id)));
    }

    /// The marker of a list item stands on the first line in it, wherever that is, and what is there goes down where the marker is higher.
    /// Without any it stands at the top, and the item is as high at least. As in Chrome 159.
    fn put_beside(&mut self, id: FragmentId, kid: &Fragment, start: LayoutUnit) {
        let own = kid.baselines[0].unwrap_or(kid.size[1]);
        let mut top = LayoutUnit::ZERO;
        if let Some(first) = self.baselines[0] {
            let more = (own - first).or_zero();
            top = first + more - own;
            self.lower(more);
            for (at, _) in &mut self.kids {
                at[1] += more;
            }
        } else {
            if self.is_through && !kid.size[1].is_zero() {
                // The margins that stand before it stand behind it once more.
                (self.is_through, self.open) = (false, self.before);
            }
            self.down = self.down.max(kid.size[1] - self.edges[BOTTOM]);
        }
        self.kids
            .push(([self.left_from(start, kid.size[0]), top], Some(id)));
    }

    /// The same on lines, whose last piece is the marker's. How much higher they are together.
    fn beside_lines(
        &mut self,
        lines: &mut [Line],
        item: u32,
        kid: &Fragment,
        start: LayoutUnit,
    ) -> LayoutUnit {
        let own = kid.baselines[0].unwrap_or(kid.size[1]);
        let first = lines.iter().find(|line| !line.height.is_zero());
        let first = first.map_or(own, |line| line.baseline - self.edges[TOP]);
        let more = (own - first).or_zero();
        let at = [
            self.left_from(start, kid.size[0]),
            self.edges[TOP] + first + more - own,
        ];
        for line in lines {
            line.top += more;
            line.baseline += more;
            for piece in &mut line.pieces {
                match piece.item == item {
                    true => piece.at = at,
                    false => piece.at[1] += more,
                }
            }
        }
        more
    }

    /// What is there of the box goes so far down.
    fn lower(&mut self, by: LayoutUnit) {
        self.down += by;
        self.reach.to[1] += by;
        self.baselines = self.baselines.map(|of| of.map(|of| of + by));
        for loose in &mut self.loose {
            *loose = loose.moved([LayoutUnit::ZERO, by]);
        }
    }

    /// css-align-3 §5.1.1: what is in the box goes down in it as one, by how much of its height that leaves free. How far that is.
    fn stand(
        &mut self,
        (standing, is_unsafe): (Standing, bool),
        free: LayoutUnit,
        lines: &mut [Line],
    ) -> LayoutUnit {
        let free = if is_unsafe { free } else { free.or_zero() };
        let by = match standing {
            Standing::Top | Standing::Baseline => LayoutUnit::ZERO,
            Standing::Middle => free.half(),
            Standing::Bottom => free,
        };
        if by.is_zero() {
            return by;
        }
        let down = |at: &mut Point| at[1] += by;
        self.kids.iter_mut().for_each(|(at, _)| down(at));
        for line in lines {
            line.top += by;
            line.baseline += by;
            line.pieces.iter_mut().for_each(|piece| down(&mut piece.at));
        }
        for waits in &mut self.held {
            waits.loose = waits.loose.moved([LayoutUnit::ZERO, by]);
            down(&mut waits.around[0]);
        }
        for loose in &mut self.loose {
            *loose = loose.moved([LayoutUnit::ZERO, by]);
        }
        self.baselines = self.baselines.map(|of| of.map(|of| of + by));
        self.end = self.end.map(|of| of + by);
        if self.first[1] != LayoutUnit::MAX {
            self.first[1] += by;
        }
        self.reach.from[1] = self.first[1].min(LayoutUnit::ZERO);
        self.reach.to[1] = (self.reach.to[1] + by).or_zero();
        by
    }

    /// The left of a box that is so wide and begins so far from where the border box does, whose text goes from there.
    fn left_from(&self, start: LayoutUnit, width: LayoutUnit) -> LayoutUnit {
        match self.is_rtl {
            true => self.width - start - width,
            false => start,
        }
    }

    /// Where a child that is out of the flow would stand: below what is there, or in a line there if it was inline.
    fn leave(&mut self, style: &BoxStyle, id: BoxId, text: &TextStyle) {
        // Of a box that is empty so far it is not known where it stands, and so nothing of its margins.
        let below = match self.is_through {
            true => LayoutUnit::ZERO,
            false => self.open.sum(),
        };
        let top = self.down + below;
        let left = match style.was_inline {
            true => {
                let within = [self.edges[LEFT], self.edges[LEFT] + self.inner.width];
                let [left, right] = self.floats.room(top, top, within);
                left + aligned(text.aligns[0], text.is_rtl, (right - left).or_zero())
            }
            false => self.start(style, text),
        };
        let at = [left, top];
        let step = self.kids.len() as u32;
        // One that was inline is not aligned among blocks, as in Chrome 159.
        let stand = match style.was_inline {
            true => Stand::point(at, text.is_rtl),
            false => Stand {
                at: [self.edges[LEFT], top],
                size: [self.inner.width, LayoutUnit::ZERO],
                ends: ends(&style.item, self.justify, text.is_rtl, false),
            },
        };
        self.loose.push(Loose::new(step, id, style, stand));
        self.kids.push((at, None));
    }

    fn start(&self, style: &BoxStyle, text: &TextStyle) -> LayoutUnit {
        let whole = self.inner.width;
        self.edges[LEFT]
            + match style.was_inline {
                true => aligned(text.aligns[0], text.is_rtl, whole),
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
            // The first in the order of the text that is something, which is not the first from the left.
            let is_there = |piece: &&Piece| match piece.shows {
                Shows::Box(_) => true,
                Shows::Text(..) | Shows::Hyphen(_) => !piece.size[0].is_zero(),
                _ => false,
            };
            let first = line.pieces.iter().filter(is_there).map(|piece| piece.item);
            let first = first.min();
            for piece in &line.pieces {
                match (&inline.items[piece.item as usize], piece.shows) {
                    (Item::Aside(id), Shows::Away) => {
                        let style = &contents.get(*id).style;
                        let below = match first.is_some_and(|first| first < piece.item) {
                            true => line.height,
                            false => LayoutUnit::ZERO,
                        };
                        let (at, is_rtl) = match style.was_inline {
                            true => ([piece.at[0], line.top], piece.is_rtl()),
                            false => ([self.start(style, text), line.top + below], text.is_rtl),
                        };
                        let stand = Stand {
                            size: [LayoutUnit::ZERO, line.height],
                            ends: ends(&style.item, self.justify, is_rtl, true),
                            ..Stand::point(at, is_rtl)
                        };
                        found.push(Loose::new(piece.item, *id, style, stand));
                    }
                    (_, Shows::Box(_)) => {
                        let kid = self.boxes[piece.item as usize].as_ref();
                        let loose = &kid.expect("it is laid out").fragment.loose;
                        found.extend(loose.iter().map(|of| of.within(piece.item, piece.at)));
                    }
                    (Item::Open(style, _), _) if style.holds != Holds::None => {
                        let parts = parts.entry(piece.item).or_insert([piece; 2]);
                        parts[1] = piece;
                    }
                    _ => {}
                }
            }
        }
        // The inline boxes around each that hold something, the innermost last.
        found.sort_by_key(|loose| loose.way.steps().next());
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
                        scrolls: false,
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

    /// What is out of the flow is placed in an area of this box that a part of it has.
    pub(crate) fn hold(&mut self, loose: Loose, around: Area, is_rtl: bool) {
        self.held.push(Waits {
            loose,
            around,
            is_rtl,
            scrolls: false,
        });
    }

    /// How high its content may be, where its style says that much.
    pub(crate) fn most_inner(&self) -> Option<LayoutUnit> {
        let most = said_height(&self.style, &self.style.most[1], self.inner, &self.edges)?;
        Some((most - self.edges[TOP] - self.edges[BOTTOM]).or_zero())
    }

    /// That of the content box of a container, along the axes that it is one for. As in Chrome 159 one whose height is `auto` has none for
    /// what is in it, whatever `min-height` or `contain-intrinsic-height` make of it.
    fn size(&self) -> InnerSize {
        let [across, down] = self.style.container;
        let height = self.inner.height.filter(|_| !self.passes);
        [
            across.then_some(self.inner.width),
            down.then(|| height.unwrap_or(LayoutUnit::ZERO)),
        ]
    }

    /// Something in it stands there and goes so far.
    pub(crate) fn reaches(&mut self, at: Point, extent: Option<Extent>) {
        self.reach = self.reach.with(at, extent);
        let was = Extent {
            from: self.first,
            ..Extent::NONE
        };
        self.first = was.with(at, extent).from;
    }

    /// The margins of something in the flow go from here to there.
    pub(crate) fn goes(&mut self, [from, to]: [LayoutUnit; 2]) {
        self.across = [self.across[0].min(from), self.across[1].max(to)];
    }

    /// Its borders and paddings alone.
    fn bare_edges(&self) -> Sides<LayoutUnit> {
        let mut edges = self.edges;
        if self.is_rtl {
            edges[LEFT] -= self.bars[0];
        }
        edges
    }

    /// How high the border box is that so high a content with its edges would make.
    pub(crate) fn outer_height(&self, space: Space, content: LayoutUnit) -> LayoutUnit {
        let style: &BoxStyle = &self.style;
        let said = height_of(style, space, &self.edges);
        let of = |size: &Size| said_height(style, size, space, &self.edges);
        let by_ratio = || {
            let own = form::by_ratio(style, &self.bare_edges(), 1, self.width)?;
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
        mut lines: Option<Vec<Line>>,
    ) -> Fragment {
        let own = self.style.clone();
        let style: &BoxStyle = &own;
        let own = Strut::of(margin(style, BOTTOM, space.width));
        let filled = match lines {
            Some(_) => self.edges[TOP] + content,
            None => content + self.open.sum(),
        };
        let filled = self.floats.end().map_or(filled, |end| end.max(filled));
        let cut = self.lines.clamp.and_then(|clamp| clamp.end);
        let cut = cut.map(|end| match lines {
            Some(_) => self.edges[TOP] + end,
            None => end,
        });
        if cut.is_some() {
            self.end = self.end.or(Some(filled));
        }
        // As in Chrome 159 a subgrid is as high as its content all the same.
        let is_part = space.given != [GivenId::default(); 2];
        let contained = style.contained[1].filter(|_| !is_part);
        let mut end = match (cut.or(contained), &lines) {
            // What stands behind the last line that is seen is nothing to the height.
            _ if cut.is_some() => {
                self.open = Strut::default();
                cut.unwrap_or_default()
            }
            (Some(height), _) => {
                self.open = Strut::default();
                self.edges[TOP] + height
            }
            (None, Some(_)) => self.edges[TOP] + content,
            (None, None) => content,
        };
        let mut open = self.open;
        let is_context = is_shut(style, space);
        let is_shut = is_context || !self.edges[BOTTOM].is_zero();
        if (is_shut || self.is_cleared) && !self.is_through {
            end += open.sum();
            open = Strut::default();
        }
        if is_context {
            // CSS 2 §10.6.7 "Auto" heights for block formatting context roots.
            let is_open = contained.is_none() && cut.is_none() && style.clamp.is_none();
            let floats = self.floats.end().filter(|_| is_open);
            end = floats.map_or(end, |floats| floats.max(end));
        }
        let content = end + self.edges[BOTTOM] + self.bars[1];
        let height = self
            .settled
            .unwrap_or_else(|| self.outer_height(space, content));
        if let Some(standing) = self.standing {
            let free = height - (filled + self.edges[BOTTOM] + self.bars[1]);
            let by = self.stand(standing, free, lines.as_deref_mut().unwrap_or_default());
            end += by;
        }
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
            None => {
                let kids = std::mem::take(&mut self.kids);
                match self.numbers.is_empty() {
                    true => Parts::Blocks(kids),
                    false => {
                        let numbers = self.numbers.iter();
                        let kids = numbers
                            .zip(kids)
                            .map(|(number, (at, id))| (*number, at, id));
                        Parts::Some(kids.collect())
                    }
                }
            }
        };
        // css-overflow-3 §2.2: the padding stands behind the content that a box scrolls.
        let padding = padding(style, space.whole());
        let flow = style.scrolls().then(|| {
            let ends = [self.across[1], self.end.unwrap_or(end)];
            let starts = [Some(self.across[0]), self.start];
            Extent {
                from: [LEFT, TOP].map(|side| {
                    let start = starts[usize::from(side == TOP)];
                    let start = start.filter(|start| *start != LayoutUnit::MAX);
                    start.map_or(LayoutUnit::MAX, |start| start - padding[side])
                }),
                to: [ends[0] + padding[RIGHT], ends[1] + padding[BOTTOM]],
            }
        });
        Fragment {
            size: [self.width, height],
            reach: self.reach,
            moved: None,
            inside: Some({
                let own = Extent {
                    from: self.first,
                    to: self.reach.to,
                };
                own.with([LayoutUnit::ZERO; 2], flow)
            }),
            padding,
            ends: [self.across[1], self.end.unwrap_or(end)],
            asks_height: false,
            is_asked: false,
            bars: self.bars,
            is_bar_left: self.is_rtl,
            is_gutter: self.is_gutter,
            parts,
            before,
            behind,
            is_through,
            // css-align-3 §9.1: that of something which is scrolled away counts as one at the border.
            baselines: match style.scrolls() {
                _ if style.is_alone => [None; 2],
                true => {
                    let within = |of: LayoutUnit| of.min(height).max(LayoutUnit::ZERO);
                    self.baselines.map(|of| of.map(within))
                }
                false => self.baselines,
            },
            loose: Vec::new(),
            away: Vec::new(),
            drawn: self.drawn.take(),
            grown: None,
            frame: self.frame,
            gap: self.gap,
            slots: self.slots.take(),
            seen: Vec::new(),
            cut: None,
            broke: std::mem::take(&mut self.broken.broke),
            clamp: None,
            is_replaced: false,
            floats: if is_context {
                Vec::new()
            } else {
                self.floats.own()
            },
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

/// How far from the start of its item a marker stands.
fn beside(node: &BoxNode, faces: &mut dyn Faces, width: LayoutUnit) -> LayoutUnit {
    let Content::Lines(inline) = &node.content else {
        unreachable!("a marker has one line");
    };
    let mark = match &inline.items[..] {
        [Item::Mark(mark, _)] => Some(*mark),
        _ => None,
    };
    let size = node.text.font.size.get();
    lists::start(mark, faces.metrics(&node.text), size, width)
}

/// CSS 2 §9.4.3: how far each item of lines is from where it would stand, by itself and by the inline boxes around it. None where nothing
/// is moved.
fn shifts(contents: &Contents, inline: &Inline, inner: Space) -> Vec<Point> {
    let is_moved = |item: &Item| {
        let position = match item {
            Item::Open(style, _) => style.position,
            Item::Atomic(id) | Item::Aside(id) | Item::Block(id) => {
                contents.get(*id).style.position
            }
            _ => return false,
        };
        position == Position::Relative
    };
    if !inline.items.iter().any(is_moved) {
        return Vec::new();
    }
    let mut around = vec![Point::default()];
    let of = |item: &Item| {
        let was = *around.last().expect("the outermost is always there");
        match item {
            Item::Open(style, _) => {
                let by = shifted(style, was, inner);
                around.push(by);
                by
            }
            Item::Close => around.pop().expect("what ends has begun"),
            Item::Atomic(id) | Item::Aside(id) | Item::Block(id) => {
                shifted(&contents.get(*id).style, was, inner)
            }
            _ => was,
        }
    };
    inline.items.iter().map(of).collect()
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
