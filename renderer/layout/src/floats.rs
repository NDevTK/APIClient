//! CSS 2 §9.5 Floats: those of a block formatting context, and the room that they leave beside each other. Places are those of the
//! margin boxes, from the corner of the box that asks.
//!
//! Residual. Not covered: css-shapes-1 `shape-outside`. The next diff builds: a room for a line that goes by the shape of what floats.
//! Absence shows as: text that stands off from a round picture in a square.

use crate::fragment::Point;
use crate::unit::LayoutUnit;

/// A float, from its upper left corner to its lower right one.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Float {
    pub is_right: bool,
    pub from: Point,
    pub to: Point,
}

impl Float {
    fn moved(self, by: Point) -> Float {
        let to = |at: Point| [at[0] + by[0], at[1] + by[1]];
        Float {
            from: to(self.from),
            to: to(self.to),
            ..self
        }
    }
}

/// One that was put, and what it changed.
#[derive(Clone, Copy, Debug)]
struct Put {
    float: Float,
    top: LayoutUnit,
    ends: [LayoutUnit; 2],
}

/// What reaches into a box from outside, by which its fragment is found again.
#[derive(Clone, PartialEq, Eq, Hash, Default, Debug)]
pub struct Beside {
    /// By how far down they go.
    all: Vec<Float>,
    /// §9.5.1 rule 5: none stands higher than one before it.
    top: LayoutUnit,
    /// How far down those at the left go, and those at the right.
    ends: [LayoutUnit; 2],
}

/// The number of such a row in the `Layouter` that has it.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug)]
pub struct BesideId(pub(crate) u32);

impl BesideId {
    pub const NONE: BesideId = BesideId(0);
}

/// The floats that a box knows while it is laid out.
#[derive(Clone, Default, Debug)]
pub struct Floats {
    now: Beside,
    /// Those that came to be in it, in their order.
    put: Vec<Put>,
}

/// How many floats there were, to which one may go back.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Mark(usize);

/// The least that a line or a box takes of the height, so that one of none has a place as well.
const LEAST: LayoutUnit = LayoutUnit::LEAST;

impl Floats {
    /// For a box whose content begins so far right of the corner that those are from.
    pub fn new(beside: &Beside, by: Point) -> Floats {
        let mut now = beside.clone();
        now.all.iter_mut().for_each(|own| *own = own.moved(by));
        now.top += by[1];
        now.ends = now.ends.map(|end| end + by[1]);
        Floats {
            now,
            put: Vec::new(),
        }
    }

    /// Nothing can be beside one, or is to go below one.
    pub fn is_empty(&self) -> bool {
        self.now.all.is_empty() && self.now.ends.iter().all(|end| end.is_zero())
    }

    pub fn mark(&self) -> Mark {
        Mark(self.put.len())
    }

    /// Those that were put since are no longer there.
    pub fn back(&mut self, Mark(to): Mark) {
        for put in self.put.drain(to..).rev() {
            let now = &mut self.now;
            let first = now.all.partition_point(|own| own.to[1] < put.float.to[1]);
            if let Some(at) = now.all[first..].iter().position(|own| *own == put.float) {
                now.all.remove(first + at);
            }
            (now.top, now.ends) = (put.top, put.ends);
        }
    }

    /// Those that go further down than this.
    fn near(&self, top: LayoutUnit) -> &[Float] {
        let first = self.now.all.partition_point(|own| own.to[1] <= top);
        &self.now.all[first..]
    }

    /// What is left between them of the room from a side to a side, from a height down to another. The right side may come before the
    /// left one.
    pub fn room(
        &self,
        top: LayoutUnit,
        bottom: LayoutUnit,
        within: [LayoutUnit; 2],
    ) -> [LayoutUnit; 2] {
        let bottom = bottom.max(top + LEAST);
        let near = self.near(top).iter().filter(|own| own.from[1] < bottom);
        near.fold(within, |[left, right], own| match own.is_right {
            true => [left, right.min(own.from[0])],
            false => [left.max(own.to[0]), right],
        })
    }

    /// Where the next one below a height ends, so that there may be more room.
    pub fn next(&self, top: LayoutUnit) -> Option<LayoutUnit> {
        self.near(top).first().map(|own| own.to[1])
    }

    /// Whether something at this height may be beside a float, or is to go below one.
    pub fn is_over(&self, top: LayoutUnit) -> bool {
        !self.near(top).is_empty() || self.now.ends.iter().any(|end| *end > top)
    }

    /// Whether a float begins further down.
    pub fn begins_below(&self, top: LayoutUnit) -> bool {
        self.near(top).iter().any(|own| own.from[1] > top)
    }

    /// §9.5.2 `clear`: how far down something goes that is to be below those at these sides.
    pub fn below(&self, clear: [bool; 2]) -> Option<LayoutUnit> {
        let ends = self.now.ends.iter().zip(clear);
        let ends = ends.filter_map(|(end, is)| (is && !end.is_zero()).then_some(*end));
        ends.max()
    }

    /// How far down the last one goes that came to be in the box.
    pub fn end(&self) -> Option<LayoutUnit> {
        self.put.iter().map(|put| put.float.to[1]).max()
    }

    /// §9.5.1 Positioning the float: as high as it may be from a height on, and then as far to its side. The corner of its margin box.
    pub fn put(
        &mut self,
        is_right: bool,
        size: Point,
        from: LayoutUnit,
        within: [LayoutUnit; 2],
    ) -> Point {
        let mut top = match self.put.is_empty() && self.now.top.is_zero() {
            true => from,
            false => from.max(self.now.top),
        };
        let size = [size[0], size[1].or_zero()];
        let [left, right] = loop {
            let room = self.room(top, top + size[1], within);
            if (room[1] - room[0]).or_zero() >= size[0].or_zero() || room == within {
                break room;
            }
            match self.next(top) {
                Some(next) => top = next,
                None => break room,
            }
        };
        let at = [
            if is_right {
                right.max(left) - size[0]
            } else {
                left
            },
            top,
        ];
        self.add(Float {
            is_right,
            from: at,
            to: [at[0] + size[0], at[1] + size[1]],
        });
        at
    }

    fn add(&mut self, float: Float) {
        let now = &mut self.now;
        self.put.push(Put {
            float,
            top: now.top,
            ends: now.ends,
        });
        now.top = float.from[1];
        let end = &mut now.ends[usize::from(float.is_right)];
        *end = (*end).max(float.to[1]);
        // One without a width is in nobody's way.
        if float.to[0] > float.from[0] {
            let at = now.all.partition_point(|own| own.to[1] <= float.to[1]);
            now.all.insert(at, float);
        }
    }

    /// Those that reach below a place, from there: what a box at that place knows of them.
    pub fn from(&self, at: Point) -> Beside {
        let back = at.map(|at| -at);
        let all = self.near(at[1]).iter().map(|own| own.moved(back));
        Beside {
            all: all.collect(),
            top: (self.now.top - at[1]).or_zero(),
            ends: self.now.ends.map(|end| (end - at[1]).or_zero()),
        }
    }

    /// Those that came to be in the box, for the one around it.
    pub fn own(&self) -> Vec<Float> {
        self.put.iter().map(|put| put.float).collect()
    }

    /// Takes those that came to be in a box that stands at a place.
    pub fn take(&mut self, inner: &[Float], at: Point) {
        inner.iter().for_each(|own| self.add(own.moved(at)));
    }
}

impl Beside {
    pub fn is_empty(&self) -> bool {
        self.all.is_empty() && self.ends.iter().all(|end| end.is_zero())
    }
}
