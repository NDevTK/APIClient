//! What a scroll changes of a page's list: the transform of what is in the box that is scrolled, of its thumb, and of what sticks to it.
//! Chrome's compositor moves these three of a property tree as well, without another paint.
//!
//! Residual. Not covered: a background that is attached to the window or to what a box scrolls, an outline around something that sticks, and
//! what sticks in something else that does: the page is painted anew for the first and the last, and the outline stays until then. The next
//! diff builds: a transform for the picture of such a background, and the parts of an outline by their boxes. Absence shows as: a page with
//! a background that stands still that takes long to be scrolled.

use crate::bars::Seen;
use crate::corners::Rounded;
use raster::list::{Moves, Node};
use raster::matrix::Matrix;
use raster::path::Rect;
use renderer_dom::node::Node as Dom;
use renderer_heap::Ref;
use renderer_layout::fragment::Point;
use renderer_layout::order::{Found, Scrolled};
use renderer_layout::place::Laid;
use renderer_layout::scrolls::{self, Sticks};
use renderer_layout::unit::LayoutUnit;

/// A box that can be scrolled, for who gives what is in it a picture of its own. The numbers are those of the list.
#[derive(Clone, PartialEq, Debug)]
pub struct Area {
    pub of: Ref<Dom>,
    pub transform: u32,
    pub clip: u32,
    /// Where it shows what is in it, in the space around it, and how far the corners of that are round where these are parts of circles.
    pub port: Rect,
    pub corners: Option<[f32; 4]>,
    /// Where all that is in it begins, from the corner of the port as nothing is scrolled, and how large it is.
    pub first: [f32; 2],
    pub size: [f32; 2],
}

impl Area {
    pub(crate) fn of(laid: Laid<'_>, own: &Scrolled, port: Rounded) -> Area {
        let (style, fragment) = (own.of.style(laid), own.of.fragment(laid));
        let ([start, _], goes) = (fragment.port(style), fragment.area(style));
        let axes =
            |of: &dyn Fn(usize) -> LayoutUnit| [of(0).round().float(), of(1).round().float()];
        Area {
            of: own.of.shown(laid).of,
            transform: own.transform,
            clip: own.clip,
            port: port.rect,
            corners: port.circles(),
            first: axes(&|axis| goes.from[axis] - start[axis]),
            size: axes(&|axis| goes.to[axis] - goes.from[axis]),
        }
    }
}

/// See the head of this file. The numbers are those of transforms in the list.
#[derive(Default, Debug)]
pub struct Scrolls {
    of: scrolls::Scrolls,
    thumbs: Vec<Thumb>,
    /// Something is painted by how far it is scrolled that no transform moves.
    pub is_fixed: bool,
    /// The transforms whose move the window does not make by itself: what is in a space with it goes by its depth as well.
    apart: Vec<u32>,
}

#[derive(Debug)]
struct Thumb {
    of: Ref<Dom>,
    transform: Node,
    axis: usize,
    /// What the bar says of its box where that is not scrolled.
    seen: Seen,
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
        self.of = scrolls::Scrolls::of(laid, found);
        self.is_fixed |= self.of.is_nested();
    }

    pub fn stuck(&self) -> Vec<Sticks> {
        let own = self.of.stuck();
        own.filter(|of| !self.apart.contains(&of.transform))
            .collect()
    }

    /// The window moves nothing by one of these.
    pub(crate) fn keeps(&mut self, all: &[u32]) {
        let stuck = self.of.stuck().map(|of| of.transform);
        self.apart = stuck.filter(|of| all.contains(of)).collect();
        self.is_fixed |= !self.apart.is_empty();
    }

    /// The transforms of the list have other numbers.
    pub(crate) fn numbered(&mut self, number: impl Fn(Node) -> Node) {
        for of in &mut self.thumbs {
            of.transform = number(of.transform);
        }
        let number = |of| number(Some(of)).expect("it has another");
        self.apart.iter_mut().for_each(|of| *of = number(*of));
        self.of.numbered(number);
    }

    /// Has the list be of the page as its boxes and the window are scrolled now. Whether that is all that a scroll makes of it.
    pub fn follows(&self, now: impl Fn(Ref<Dom>) -> Point, window: Point, to: &mut Moves) -> bool {
        let at = self.of.at(now);
        if self.is_fixed {
            return self.of.is_at(&at, window);
        }
        for (transform, by) in self.of.shifts(&at, window) {
            let [x, y] = by.map(LayoutUnit::float);
            to.matrices.push((transform, Matrix::shift(x, y)));
        }
        for of in &self.thumbs {
            let mut boxes = self.of.boxes.iter().zip(&at);
            let own = boxes.find(|(own, _)| own.of == of.of);
            let (own, at) = own.expect("a box with a thumb can be scrolled");
            let [first, _] = own.ends;
            let seen = Seen {
                at: [at[0] - first[0], at[1] - first[1]],
                ..of.seen.clone()
            };
            let [x, y] = along(&seen, of.axis);
            let transform = of.transform.expect("it is in the list");
            to.matrices.push((transform, Matrix::shift(x, y)));
        }
        true
    }
}
