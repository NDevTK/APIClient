//! What layout gives: where the parts of a box are, each from the corner of the box's own border. It is written once, and boxes that are
//! alike in one space have one (docs/renderer-design.md §15).

use crate::style::Sides;
use crate::unit::LayoutUnit;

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

#[derive(Debug)]
pub struct Fragment {
    /// Width and height of the border box.
    pub size: Point,
    pub parts: Parts,
    /// The width of the scroll bar at its right, and the height of that at its lower edge.
    pub bars: Point,
    /// How far right and down from its corner what is in it goes, where that is further than its own border.
    pub reach: Point,
    /// The same for itself, where it is a box that scrolls or cuts off what is in it: nothing of that reaches out of it.
    pub inside: Point,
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
}

#[derive(Debug)]
pub enum Parts {
    Blocks(Vec<(Point, FragmentId)>),
    Lines(Vec<Line>),
}

#[derive(Debug)]
pub struct Line {
    pub top: LayoutUnit,
    pub height: LayoutUnit,
    /// From the box's upper edge.
    pub baseline: LayoutUnit,
    pub pieces: Vec<Piece>,
}

/// What a line has of an item.
#[derive(Debug)]
pub struct Piece {
    /// The item's number.
    pub item: u32,
    pub at: Point,
    pub size: Point,
    pub shows: Shows,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shows {
    /// Units of the text from the one to before the other.
    Text(u32, u32),
    /// A part of an inline box.
    Inline,
    Box(FragmentId),
}
