//! What a scroll moves among the boxes that were found: all that is in the box that is scrolled, and what sticks to it.

use crate::fragment::Point;
use crate::order::{Found, Stuck};
use crate::place::{Held, Laid, scrolls_to};
use crate::unit::LayoutUnit;
use renderer_dom::Node;
use renderer_heap::Ref;

/// The boxes that can be scrolled, and what sticks to one of them or to the window. The numbers are those of transforms.
#[derive(Default, Debug)]
pub struct Scrolls {
    pub boxes: Vec<Scroller>,
    stuck: Vec<Stuck>,
    /// How far the window was scrolled.
    window: Point,
}

#[derive(Debug)]
pub struct Scroller {
    pub of: Ref<Node>,
    transform: u32,
    was: Point,
    /// How far it can be scrolled at the least and at the most.
    pub ends: [Point; 2],
}

/// A box that sticks: its transform, that of what is in the box that scrolls it, or none for the window, and what holds it where that is
/// not scrolled: along each axis the two of a `Held`, that of its end first, in pixels.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Sticks {
    pub transform: u32,
    pub by: Option<u32>,
    pub held: [[Option<[f64; 2]>; 2]; 2],
}

fn less(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1]]
}

impl Scrolls {
    pub fn of(laid: Laid<'_>, found: &mut Found) -> Scrolls {
        let boxes = found.scrolled.iter().map(|own| {
            let (style, fragment) = (own.of.style(laid), own.of.fragment(laid));
            let [start, size] = fragment.port(style);
            let of = own.of.shown(laid).of;
            Scroller {
                of,
                transform: own.transform,
                was: laid.gone(of, style, fragment),
                ends: scrolls_to(fragment.area(style), start, size),
            }
        });
        Scrolls {
            boxes: boxes.collect(),
            stuck: std::mem::take(&mut found.stuck),
            window: (laid.scrolled)(laid.document()),
        }
    }

    /// The transforms have other numbers.
    pub fn numbered(&mut self, number: impl Fn(u32) -> u32) {
        let boxes = self.boxes.iter_mut().map(|of| &mut of.transform);
        let stuck = self.stuck.iter_mut().map(|of| &mut of.transform);
        boxes.chain(stuck).for_each(|of| *of = number(*of));
    }

    pub fn stuck(&self) -> impl Iterator<Item = Sticks> + '_ {
        self.stuck.iter().map(|of| {
            let by = of.by.map(|by| &self.boxes[by as usize]);
            let was = by.map_or(self.window, |by| by.was);
            Sticks {
                transform: of.transform,
                by: by.map(|by| by.transform),
                held: [0, 1].map(|axis: usize| {
                    let Held { end, start } = of.held[axis].before(was[axis]);
                    [end, start].map(|of| of.map(|of| of.map(LayoutUnit::pixels)))
                }),
            }
        })
    }

    /// Whether no transform moves something as it is to be moved: it sticks in another that does.
    pub fn is_nested(&self) -> bool {
        self.stuck.iter().any(|of| of.is_in_other)
    }

    /// How far each box is scrolled, by what `now` says of its element.
    pub fn at(&self, now: impl Fn(Ref<Node>) -> Point) -> Vec<Point> {
        let at = |of: &Scroller| {
            let ([first, last], now) = (of.ends, now(of.of));
            [0, 1].map(|axis: usize| now[axis].max(first[axis]).min(last[axis]))
        };
        self.boxes.iter().map(at).collect()
    }

    /// Whether each and the window are where they were.
    pub fn is_at(&self, at: &[Point], window: Point) -> bool {
        window == self.window && self.boxes.iter().zip(at).all(|(of, at)| of.was == *at)
    }

    /// What each transform moves once the boxes and the window are scrolled so far.
    pub fn shifts<'a>(
        &'a self,
        at: &'a [Point],
        window: Point,
    ) -> impl Iterator<Item = (u32, Point)> + 'a {
        let boxes = self.boxes.iter().zip(at);
        let boxes = boxes.map(|(of, at)| (of.transform, less([LayoutUnit::ZERO; 2], *at)));
        let stuck = self.stuck.iter().map(move |of| {
            let further = match of.by {
                Some(by) => less(at[by as usize], self.boxes[by as usize].was),
                None => less(window, self.window),
            };
            (of.transform, of.moved(further))
        });
        boxes.chain(stuck)
    }
}
