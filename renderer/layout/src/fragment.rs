//! What layout gives: where the parts of a box are, each from the corner of the box's own border. It is written once, and boxes that are
//! alike in one space have one (docs/renderer-design.md §15).

use crate::columns::page::Broke;
use crate::ellipsis::Ellipsis;
use crate::floats::Float;
use crate::grid::Drawn;
use crate::justify::Spread;
use crate::lines::Units;
use crate::place::Area;
use crate::store::BoxId;
use crate::style::{BOTTOM, BoxStyle, Holds, LEFT, Position, RIGHT, Sides, TOP};
use crate::tree::InnerSize;
use crate::unit::LayoutUnit;
use std::sync::Arc;

/// From the left, and from above.
pub type Point = [LayoutUnit; 2];

/// CSS 2 §8.3.1 Collapsing margins: the greatest of adjoining margins, and the least of the negative ones.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct Strut {
    most: LayoutUnit,
    least: LayoutUnit,
}

impl Strut {
    pub fn of(margin: LayoutUnit) -> Strut {
        Strut {
            most: margin.or_zero(),
            least: margin.min(LayoutUnit::ZERO),
        }
    }

    pub fn with(self, other: Strut) -> Strut {
        Strut {
            most: self.most.max(other.most),
            least: self.least.min(other.least),
        }
    }

    pub fn sum(self) -> LayoutUnit {
        self.most + self.least
    }
}

/// The number of a fragment in the `Layouter` that made it.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct FragmentId(pub(crate) u32);

/// A rectangle around a box and more, from the corner of the box: how far left and up it goes, which is never more than nothing, and how
/// far right and down.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct Extent {
    pub from: Point,
    pub to: Point,
}

impl Extent {
    pub fn of(size: Point) -> Extent {
        Extent {
            to: size,
            ..Extent::default()
        }
    }

    /// That of nothing: what is put in it alone says where it begins.
    pub const NONE: Extent = Extent {
        from: [LayoutUnit::MAX; 2],
        to: [LayoutUnit::ZERO; 2],
    };

    /// With another in it, that begins at a place.
    pub fn with(self, at: Point, other: Option<Extent>) -> Extent {
        let Some(other) = other else {
            return self;
        };
        Extent {
            from: [0, 1].map(|axis: usize| self.from[axis].min(at[axis] + other.from[axis])),
            to: [0, 1].map(|axis: usize| self.to[axis].max(at[axis] + other.to[axis])),
        }
    }
}

#[derive(Debug)]
pub struct Fragment {
    /// Width and height of the border box.
    pub size: Point,
    pub parts: Parts,
    /// The width of the scroll bar at its right, or at its left where its text goes from the right, and the height of that at its lower edge.
    pub bars: Point,
    pub is_bar_left: bool,
    /// The first of them is only the room for one: `Bars::is_stable`.
    pub is_gutter: bool,
    /// How far what is in it goes.
    pub reach: Extent,
    /// How far it goes with all that for the boxes around it, where it has a transform.
    pub moved: Option<Extent>,
    /// From where to where that goes for itself, as far as css-overflow-3 §2.2 "scrollable overflow area" has a way there: nothing of a box
    /// that scrolls or cuts off reaches out of it.
    pub inside: Option<Extent>,
    pub padding: Sides<LayoutUnit>,
    /// Where the margins of what is in its flow end.
    pub ends: Point,
    /// Its height, or that of something in it, is a share of the height of the space around: another height, another fragment.
    pub asks_height: bool,
    /// The height of something in it is a share of its own.
    pub is_asked: bool,
    /// The margins that stand before it and behind it, its own with those of its children that collapse with them.
    pub before: Strut,
    pub behind: Strut,
    /// CSS 2 §8.3.1: all its margins collapse with each other, since nothing is between them.
    pub is_through: bool,
    /// How far below its upper edge its first and its last baseline are.
    pub baselines: [Option<LayoutUnit>; 2],
    /// The boxes in it that are out of the flow and that something around it holds.
    pub loose: Vec<Loose>,
    /// It shows something of its own: CSS 2 §9.5 has no float overlap it.
    pub is_replaced: bool,
    /// Those that it holds, or that an inline box in its lines does.
    pub away: Vec<Away>,
    /// The floats in it that what stands behind it is beside as well, of a box that begins no formatting context of its own.
    pub floats: Vec<Float>,
    /// Of a table: the part without its captions, which its borders are around. css-tables-3 §5.3.1.
    /// Of a fieldset with a legend that is higher than its border: from the middle of the legend down.
    pub frame: Option<Area>,
    /// Of a fieldset: where its legend stands, behind which its border is not painted. Nothing where it has none.
    pub gap: Option<Area>,
    /// Of a table whose borders are collapsed: from where to where its columns go and its rows, from its corner.
    pub slots: Option<Arc<[Vec<[LayoutUnit; 2]>; 2]>>,
    /// Of a part of a table with cells: where those are that begin in it, which its background is seen in. §5.3.2.
    pub seen: Vec<Area>,
    /// The tracks of a grid container.
    pub drawn: Option<Arc<Drawn>>,
    /// Of a container for size queries: what was made of it for its size.
    pub grown: Option<Grown>,
    /// Of a box that columns cut, what part this one is.
    pub cut: Option<Cut>,
    pub broke: Broke,
    /// Where `-webkit-line-clamp` counts the lines in it: how many were left before it, and how many are behind it.
    pub clamp: Option<[i32; 2]>,
}

/// The box of a container with what is in it, and the size that its content box has: see `Content::Later`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Grown {
    pub id: BoxId,
    pub size: InnerSize,
}

/// css-break-3 §5.4 `box-decoration-break: slice`: how much of a box is in the columns before, and how high all of it is together.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Cut {
    pub above: LayoutUnit,
    pub whole: LayoutUnit,
}

impl Fragment {
    /// One that has nothing of its own but its size and what stands in it.
    pub(crate) fn of_kids(size: Point, kids: Vec<(Point, Option<FragmentId>)>) -> Fragment {
        let zero = [LayoutUnit::ZERO; 2];
        Fragment {
            size,
            parts: Parts::Blocks(kids),
            bars: zero,
            is_bar_left: false,
            is_gutter: false,
            reach: Extent::default(),
            moved: None,
            inside: None,
            padding: [LayoutUnit::ZERO; 4],
            ends: size,
            asks_height: false,
            is_asked: false,
            before: Strut::default(),
            behind: Strut::default(),
            is_through: false,
            baselines: [None; 2],
            is_replaced: false,
            loose: Vec::new(),
            away: Vec::new(),
            floats: Vec::new(),
            frame: None,
            gap: None,
            slots: None,
            seen: Vec::new(),
            drawn: None,
            grown: None,
            cut: None,
            broke: Broke::default(),
            clamp: None,
        }
    }

    /// Its bars without the room for one that is not there.
    pub fn shown_bars(&self) -> Point {
        match self.is_gutter {
            true => [LayoutUnit::ZERO, self.bars[1]],
            false => self.bars,
        }
    }

    /// The padding box of a box with this style, without its scroll bars.
    pub fn port(&self, style: &BoxStyle) -> Area {
        let mut start = [LEFT, TOP].map(|side| style.border[side]);
        let end = [RIGHT, BOTTOM].map(|side| style.border[side]);
        let size = [0, 1].map(|axis: usize| {
            (self.size[axis] - start[axis] - end[axis] - self.bars[axis]).or_zero()
        });
        if self.is_bar_left {
            start[0] += self.bars[0];
        }
        [start, size]
    }

    /// cssom-view-1 §2 "scrolling area", which has the padding box in it.
    pub fn area(&self, style: &BoxStyle) -> Extent {
        let [start, size] = self.port(style);
        let own = Extent {
            from: start,
            to: [0, 1].map(|axis: usize| start[axis] + size[axis]),
        };
        own.with([LayoutUnit::ZERO; 2], self.inside)
    }

    /// Its border box and what is in it.
    pub(crate) fn whole(&self) -> Extent {
        Extent::default()
            .with([LayoutUnit::ZERO; 2], Some(Extent::of(self.size)))
            .with([LayoutUnit::ZERO; 2], Some(self.reach))
    }

    /// css-overflow-3 §2.2 Scrollable Overflow: what it is for the boxes around it. None for one that adds nothing: in Chrome 159 one
    /// without a width or without a height.
    pub fn extent(&self) -> Option<Extent> {
        let whole = self.moved.unwrap_or_else(|| self.whole());
        let is_flat = [0, 1]
            .iter()
            .any(|axis: &usize| whole.from[*axis] >= whole.to[*axis]);
        (!is_flat).then_some(whole)
    }

    /// The boxes in one that is not cut, none where it has lines.
    pub(crate) fn kids(&self) -> &[(Point, Option<FragmentId>)] {
        match &self.parts {
            Parts::Blocks(kids) => kids,
            _ => &[],
        }
    }

    /// The box in it that is the first, or so much further, with its number among the children of the box.
    pub(crate) fn kid(&self, at: usize) -> Option<(u32, Point, Option<FragmentId>)> {
        match &self.parts {
            Parts::Blocks(kids) => kids.get(at).map(|(by, id)| (at as u32, *by, *id)),
            Parts::Some(kids) => kids.get(at).copied(),
            Parts::Lines(_) | Parts::Columns(_) => None,
        }
    }

    /// All of these.
    pub fn numbered(&self) -> impl Iterator<Item = (u32, Point, Option<FragmentId>)> + '_ {
        (0..).map_while(|at| self.kid(at))
    }

    /// The one of a number, or none if it is not in this part of its box.
    pub(crate) fn kid_of(&self, number: u32) -> Option<(Point, Option<FragmentId>)> {
        let at = match &self.parts {
            Parts::Some(kids) => kids.binary_search_by_key(&number, |kid| kid.0).ok()?,
            _ => number as usize,
        };
        self.kid(at).map(|(_, by, id)| (by, id))
    }
}

/// An edge of a box, or its middle, as it stands in what is around it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Edge {
    Start,
    Center,
    End,
}

/// css-position-3 §3.5.3 "static-position rectangle": where a box that is out of the flow would stand, and which of its edges is there.
#[derive(Clone, Copy, Debug)]
pub struct Stand {
    pub at: Point,
    pub size: Point,
    pub ends: [Edge; 2],
}

impl Stand {
    /// Where nothing is to align in: at the start of a line that goes so.
    pub(crate) fn point(at: Point, is_rtl: bool) -> Stand {
        let across = if is_rtl { Edge::End } else { Edge::Start };
        Stand {
            at,
            size: [LayoutUnit::ZERO; 2],
            ends: [across, Edge::Start],
        }
    }
}

/// The way from a box down to one in it: the number among the children or the items of each that is on it. A longer one shares its end.
#[derive(Clone, Default, Debug)]
pub struct Way(Option<Arc<(u32, Way)>>);

impl Way {
    /// The same from the box around, which has the beginning of this as its child of a number.
    pub(crate) fn behind(&self, step: u32) -> Way {
        Way(Some(Arc::new((step, self.clone()))))
    }

    pub fn steps(&self) -> impl Iterator<Item = u32> + '_ {
        let mut next = &self.0;
        std::iter::from_fn(move || {
            let (step, rest) = &**next.as_ref()?;
            next = &rest.0;
            Some(*step)
        })
    }
}

impl Drop for Way {
    /// One step after the other, since the page decides how many there are.
    fn drop(&mut self) {
        let mut next = self.0.take();
        while let Some(step) = next {
            next = Arc::into_inner(step).and_then(|(_, mut rest)| rest.0.take());
        }
    }
}

/// A box that is out of the flow and waits for its containing block.
#[derive(Clone, Debug)]
pub struct Loose {
    /// From the box of the fragment.
    pub way: Way,
    pub id: BoxId,
    pub is_fixed: bool,
    /// As in `BoxStyle`.
    pub is_top: bool,
    pub stand: Stand,
}

impl Loose {
    /// For a child of a number that would stand there, aligned in the rectangle that this is.
    pub(crate) fn new(step: u32, id: BoxId, style: &BoxStyle, stand: Stand) -> Loose {
        Loose {
            way: Way::default().behind(step),
            id,
            is_fixed: style.position == Position::Fixed,
            is_top: style.is_top,
            stand,
        }
    }

    /// The same for the box around the one of the fragment, whose child of a number that is and stands at a place.
    pub(crate) fn within(&self, step: u32, at: Point) -> Loose {
        Loose {
            way: self.way.behind(step),
            ..self.moved(at)
        }
    }

    /// The same for the window. One of the top layer would stand at its corner: css-position-4 §3.1.
    pub(crate) fn in_window(self, room: Point, is_rtl: bool) -> Loose {
        if !self.is_top {
            return self;
        }
        let across = if is_rtl { Edge::End } else { Edge::Start };
        let stand = Stand {
            at: Point::default(),
            size: room,
            ends: [across, Edge::Start],
        };
        Loose { stand, ..self }
    }

    pub(crate) fn moved(&self, by: Point) -> Loose {
        let at = [0, 1].map(|axis: usize| self.stand.at[axis] + by[axis]);
        Loose {
            stand: Stand { at, ..self.stand },
            ..self.clone()
        }
    }
}

impl Holds {
    pub(crate) fn takes(self, loose: &Loose) -> bool {
        match self {
            Holds::None => false,
            _ if loose.is_top => false,
            Holds::Absolute => !loose.is_fixed,
            Holds::All => true,
        }
    }
}

/// A box that is out of the flow, in the one that holds it.
#[derive(Clone, Debug)]
pub struct Away {
    /// As that of `Loose`.
    pub way: Way,
    pub id: BoxId,
    pub is_fixed: bool,
    pub is_top: bool,
    pub at: Point,
    /// Its containing block: the corner and the size.
    pub around: [Point; 2],
    pub fragment: FragmentId,
}

impl Away {
    /// The same in another place.
    pub(crate) fn moved(&self, by: Point) -> Away {
        Away {
            at: [self.at[0] + by[0], self.at[1] + by[1]],
            ..self.clone()
        }
    }
}

#[derive(Debug)]
pub enum Parts {
    /// Each with its place. One that is out of the flow has none here: see `Fragment::away`.
    Blocks(Vec<(Point, Option<FragmentId>)>),
    /// Those that a part of a box has of its children, each with its number.
    Some(Vec<(u32, Point, Option<FragmentId>)>),
    /// The parts of the box itself, one in each column.
    Columns(Vec<(Point, FragmentId)>),
    Lines(Vec<Line>),
}

impl Parts {
    pub fn is_empty(&self) -> bool {
        match self {
            Parts::Blocks(all) => all.is_empty(),
            Parts::Some(all) => all.is_empty(),
            Parts::Columns(all) => all.is_empty(),
            Parts::Lines(all) => all.is_empty(),
        }
    }
}

#[derive(Debug)]
pub struct Line {
    pub top: LayoutUnit,
    pub height: LayoutUnit,
    /// From the box's upper edge.
    pub baseline: LayoutUnit,
    /// From where to where it is filled, before anything in it is moved by `position: relative`.
    pub span: [LayoutUnit; 2],
    /// From where to where it goes without the spaces that hang behind its end, where there are any: nothing around it reaches out for
    /// those.
    pub shown: Option<[LayoutUnit; 2]>,
    /// How its paragraph goes.
    pub is_rtl: bool,
    /// The first of its units in the text of the box.
    pub unit: u32,
    /// What its letters are wider by, where it is justified.
    pub spread: Option<Box<Spread>>,
    pub pieces: Vec<Piece>,
    /// It is cut, and ends with a sign for that.
    pub ellipsis: Option<Box<Ellipsis>>,
}

/// What a line has of an item.
#[derive(Clone, Copy, Debug)]
pub struct Piece {
    /// The item's number.
    pub item: u32,
    pub at: Point,
    pub size: Point,
    pub shows: Shows,
    /// Of a text or a box its level: UAX #9. One that is odd goes from the right.
    pub level: u8,
}

impl Piece {
    pub fn is_rtl(&self) -> bool {
        self.level & 1 == 1
    }

    /// Its place in the order of the text.
    pub fn item_and_unit(&self) -> (u32, u32) {
        match self.shows {
            Shows::Text(start, _) => (self.item, start),
            _ => (self.item, 0),
        }
    }

    /// The units of the text that it shows.
    pub fn units(&self) -> Units {
        let Shows::Text(start, end) = self.shows else {
            unreachable!("only a text has units");
        };
        Units {
            range: start as usize..end as usize,
            is_rtl: self.is_rtl(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shows {
    /// Units of the text from the one to before the other.
    Text(u32, u32),
    /// What the line has behind this unit, where a word is parted.
    Hyphen(u32),
    /// A part of an inline box, and whether its left and its right edge are there.
    Inline([bool; 2]),
    Box(FragmentId),
    /// One that is out of the flow would stand here.
    Away,
}
