//! What a scroll changes of a page's list: the transform of what is in the box that is scrolled, of its thumb, and of what sticks to it.
//! Chrome's compositor moves these three of a property tree as well, without another paint.
//!
//! Residual. Not covered: a background that is attached to the window or to what a box scrolls, an outline around something that sticks, and
//! what sticks in something else that does: the page is painted anew for the first and the last, and the outline stays until then. The next
//! diff builds: a transform for the picture of such a background, and the parts of an outline by their boxes. Absence shows as: a page with
//! a background that stands still that takes long to be scrolled.

use crate::bars::Seen;
use raster::list::{Moves, Node};
use raster::matrix::Matrix;
use renderer_dom::node::Node as Dom;
use renderer_heap::Ref;
use renderer_layout::fragment::Point;
use renderer_layout::order::{Found, Stuck};
use renderer_layout::place::{Laid, scrolls_to};
use renderer_layout::unit::LayoutUnit;

/// See the head of this file. The numbers are those of transforms in the list.
#[derive(Default, Debug)]
pub struct Scrolls {
    boxes: Vec<Moved>,
    thumbs: Vec<Thumb>,
    stuck: Vec<Stuck>,
    /// How far the window was scrolled.
    window: Point,
    /// Something is painted by how far it is scrolled that no transform moves.
    pub is_fixed: bool,
}

#[derive(Debug)]
struct Moved {
    of: Ref<Dom>,
    transform: Option<u32>,
    was: Point,
    /// How far it can be scrolled at the least and at the most.
    ends: [Point; 2],
}

#[derive(Debug)]
struct Thumb {
    of: Ref<Dom>,
    transform: Option<u32>,
    axis: usize,
    /// What the bar says of its box where that is not scrolled.
    seen: Seen,
}

fn matrix(by: Point) -> Matrix {
    let [x, y] = by.map(LayoutUnit::float);
    Matrix::shift(x, y)
}

/// Where a thumb is along its bar, from the place that it has at the beginning.
pub(crate) fn along(seen: &Seen, axis: usize) -> [f32; 2] {
    let mut by = [0.0; 2];
    by[axis] = seen.thumb(axis);
    by
}

impl Scrolls {
    /// A thumb is in this transform. `seen` says where it is now.
    pub(crate) fn has_thumb(&mut self, of: Ref<Dom>, transform: Node, axis: usize, seen: Seen) {
        self.thumbs.push(Thumb {
            of,
            transform,
            axis,
            seen,
        });
    }

    /// All was painted.
    pub(crate) fn ends(&mut self, laid: Laid<'_>, found: &mut Found) {
        self.window = (laid.scrolled)(laid.document());
        self.boxes = (found.scrolled.iter())
            .map(|own| {
                let (style, fragment) = (own.of.style(laid), own.of.fragment(laid));
                let [start, size] = fragment.port(style);
                let of = own.of.shown(laid).of;
                Moved {
                    of,
                    transform: Some(own.transform),
                    was: laid.gone(of, style, fragment),
                    ends: scrolls_to(fragment.area(style), start, size),
                }
            })
            .collect();
        self.stuck = std::mem::take(&mut found.stuck);
        self.is_fixed |= self.stuck.iter().any(|of| of.is_in_other);
    }

    /// The transforms of the list have other numbers.
    pub(crate) fn numbered(&mut self, number: impl Fn(Node) -> Node) {
        for of in &mut self.boxes {
            of.transform = number(of.transform);
        }
        for of in &mut self.thumbs {
            of.transform = number(of.transform);
        }
        for of in &mut self.stuck {
            of.transform = number(Some(of.transform)).expect("it has another");
        }
    }

    /// Has the list be of the page as its boxes are scrolled now, none of them the window. Whether that is all that a scroll makes of it.
    pub fn follows(&self, now: impl Fn(Option<Ref<Dom>>) -> Point, to: &mut Moves) -> bool {
        let zero = LayoutUnit::ZERO;
        let less = |a: Point, b: Point| [0, 1].map(|axis: usize| a[axis] - b[axis]);
        let at = |of: &Moved| {
            let ([first, last], now) = (of.ends, now(Some(of.of)));
            [0, 1].map(|axis: usize| now[axis].max(first[axis]).min(last[axis]))
        };
        let window = now(None);
        let is_same = window == self.window && self.boxes.iter().all(|of| at(of) == of.was);
        if self.is_fixed {
            return is_same;
        }
        let mut put = |transform: Option<u32>, matrix| {
            let transform = transform.expect("it is in the list");
            to.matrices.push((transform, matrix));
        };
        for of in &self.boxes {
            put(of.transform, matrix(less([zero; 2], at(of))));
        }
        for of in &self.thumbs {
            let own = self.boxes.iter().find(|own| own.of == of.of);
            let own = own.expect("a box with a thumb can be scrolled");
            let seen = Seen {
                at: less(at(own), own.ends[0]),
                ..of.seen
            };
            let [x, y] = along(&seen, of.axis);
            put(of.transform, Matrix::shift(x, y));
        }
        for of in &self.stuck {
            let further = match of.by {
                Some(by) => {
                    let own = &self.boxes[by as usize];
                    less(at(own), own.was)
                }
                None => less(window, self.window),
            };
            put(Some(of.transform), matrix(of.moved(further)));
        }
        true
    }
}
