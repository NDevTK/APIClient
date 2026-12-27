//! cssom-view-1 §5 "hit test": the boxes that a point lies in, by the order in which they are painted, of which the last is on top.
//!
//! Residual. Not covered: the round corner of a box, `clip-path`, and the areas of an image's map. The next diff builds: the shape of a box
//! in this crate, which the painter has of its own. Absence shows as: an element found at the point beside its round corner.

use crate::fragment::Shows;
use crate::order::{Eye, Found, Order, PieceOf, Unit};
use crate::place::Laid;
use crate::style::{LEFT, TOP};
use crate::unit::LayoutUnit;
use renderer_base::Work;
use renderer_css::style::Style;
use renderer_dom::node::Node;
use renderer_dom::{Kind, Tree};
use renderer_heap::Ref;
use std::task::Poll;

/// Whether an element takes the point, by its style: css-ui-4 §6 `pointer-events` among what says so.
pub type Takes<'a> = &'a dyn Fn(Ref<Node>, &Style) -> bool;

/// A search for what is at a point.
pub struct Hit {
    order: Order,
    at: At,
}

struct At {
    /// On the page, whose corner is that of its first box as nothing is scrolled.
    point: [f64; 2],
    /// Where that is in the space of each transform, or none for one that shows the plane from its side.
    points: Vec<Option<[f64; 2]>>,
    /// What it lies in, the one on top last, and whether it is a text of that.
    found: Vec<Ref<Node>>,
    is_text: bool,
    /// The box among these that is on top, and where the point is in its space.
    on: Option<(Unit, [f64; 2])>,
}

struct Looks<'a> {
    at: &'a mut At,
    takes: Takes<'a>,
}

impl Hit {
    pub fn new(laid: Laid<'_>, point: [f64; 2]) -> Hit {
        Hit {
            order: Order::new(laid),
            at: At {
                point,
                points: Vec::new(),
                found: Vec::new(),
                is_text: false,
                on: None,
            },
        }
    }

    /// Goes on. Ready with the elements that the point lies in, the one on top first and each once.
    pub fn step(
        &mut self,
        laid: Laid<'_>,
        takes: Takes<'_>,
        work: &mut Work,
    ) -> Poll<Vec<Ref<Node>>> {
        let at = &mut self.at;
        while self.order.step(laid, &mut Looks { at, takes }, work) {
            if work.is_done() {
                return Poll::Pending;
            }
        }
        let mut found: Vec<Ref<Node>> = Vec::new();
        for r in at.found.drain(..).rev() {
            if !found.contains(&r) {
                found.push(r);
            }
        }
        Poll::Ready(found)
    }

    /// Once `step` is ready: the box that is on top at the point, and where that is in the box's space.
    pub fn on(&self) -> Option<(Unit, [f64; 2])> {
        self.at.on
    }
}

impl Hit {
    /// Whether the point lies in a text of the one on top, and not only in its box.
    pub fn is_text(&self) -> bool {
        self.at.is_text
    }
}

impl At {
    fn is_in(
        &mut self,
        all: &Found,
        unit: Unit,
        by: [LayoutUnit; 2],
        size: [LayoutUnit; 2],
    ) -> bool {
        for of in &all.transforms[self.points.len()..] {
            let around = match of.parent {
                Some(parent) => self.points[parent as usize],
                None => Some(self.point),
            };
            let own = around.and_then(|point| Some(of.map.inverse()?.point(point)));
            self.points.push(own);
        }
        let point = match unit.space.transform {
            Some(of) => self.points[of as usize],
            None => Some(self.point),
        };
        point.is_some_and(|point| {
            [0, 1].into_iter().all(|axis: usize| {
                let from = (unit.at[axis] + by[axis]).pixels();
                (from..from + size[axis].pixels()).contains(&point[axis])
            })
        })
    }

    /// Whether the point is inside of all that cut a box.
    fn is_seen(&mut self, laid: Laid<'_>, all: &Found, unit: Unit) -> bool {
        let mut clip = unit.clip;
        while let Some(of) = clip {
            let of = all.clips[of as usize];
            let (border, size) = (of.of.style(laid).border, of.of.fragment(laid).size);
            let [top, right, bottom, left] = border;
            let size = [size[0] - left - right, size[1] - top - bottom];
            if !self.is_in(all, of.of, [border[LEFT], border[TOP]], size) {
                return false;
            }
            clip = of.parent;
        }
        true
    }
}

impl Eye for Looks<'_> {
    fn enter(&mut self, _: Laid<'_>, _: &Found, unit: Unit) -> Option<Unit> {
        // One that is not seen for its opacity is there for a pointer.
        Some(unit)
    }

    fn block(&mut self, laid: Laid<'_>, found: &mut Found, unit: Unit) {
        let (shown, size) = (unit.shown(laid), unit.fragment(laid).size);
        let is_one = |style: &Style| (self.takes)(shown.of, style);
        // What an element says takes a look at all that is around it, and few boxes are at the point.
        if self.at.is_in(found, unit, Default::default(), size)
            && shown.style.as_deref().is_some_and(is_one)
            && self.at.is_seen(laid, found, unit)
        {
            self.at.found.push(shown.of);
            self.at.is_text = false;
            let point = match unit.space.transform {
                Some(of) => self.at.points[of as usize],
                None => Some(self.at.point),
            };
            self.at.on = point.map(|point| (unit, point));
        }
    }

    fn piece(&mut self, laid: Laid<'_>, found: &Found, of: PieceOf<'_>, _: &mut Work) {
        let (unit, piece) = (of.own.unit, of.piece);
        let shown = unit.shown(laid).kids[piece.item as usize];
        let shown = laid.boxes.shown(shown.expect("what is seen says how"));
        let element = match laid.mem.get(shown.of).is_a(Kind::Text) {
            true => laid.mem.get(shown.of).parent(),
            false => shown.of,
        };
        let is_one = |style: &Style| (self.takes)(element, style);
        if self.at.is_in(found, unit, piece.at, piece.size)
            && shown.style.as_deref().is_some_and(is_one)
            && self.at.is_seen(laid, found, unit)
        {
            self.at.found.push(element);
            self.at.is_text = matches!(piece.shows, Shows::Text(..));
        }
    }
}
