//! cssom-view-1 §5 "hit test": the boxes that a point lies in, by the order in which they are painted, of which the last is on top.
//!
//! One walk over a page's boxes lists where each stands. The list serves for every point as long as nothing but a scroll moves them.
//!
//! Residual. Not covered: the round corners by which a box cuts what is in it, a `clip-path` that names an element of SVG, and the areas of an
//! image's map. The next diff builds: the shape of the first by shape.rs, as that of a box is. Absence shows as: what is in a round box found
//! at the point beside its corner.

use crate::fragment::{FragmentId, Line, Piece, Point, Shows};
use crate::order::{ClipTo, Eye, Found, Lines, Order, PieceOf, Transform, Unit};
use crate::place::Laid;
use crate::scrolls::Scrolls;
use crate::shape::{self, Cut, Edges, Shape};
use crate::space::{self, Plane};
use crate::store::BoxId;
use crate::tree::{Content, ShownId};
use crate::unit::LayoutUnit;
use renderer_base::Work;
use renderer_base::hash::Seeded;
use renderer_css::style::Style;
use renderer_css::transform::Flat;
use renderer_dom::node::Node;
use renderer_dom::{Kind, QName, Tree};
use renderer_heap::Ref;
use renderer_js::store::Name;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// From a corner on the page, whose own is that of its first box as nothing is scrolled, to before the other, in the space of a transform.
#[derive(Clone, Copy)]
struct Area {
    space: Option<u32>,
    from: [f64; 2],
    to: [f64; 2],
}

/// What a point may lie in.
struct Place {
    area: Area,
    /// What of the area it is, where its corners are round, by its number in `Places::rounds`.
    round: Option<u32>,
    clip: Option<u32>,
    element: Ref<Node>,
    shown: ShownId,
    of: Of,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Of {
    /// By its number in `Places::units`.
    Box(u32),
    Text,
    Inline,
    /// A line of the element, which is on top of the boxes of blocks as far as it is filled: BoxFragmentPainter::HitTestLineBoxFragment.
    Line,
    /// What is in the box of an `svg`, by its number likewise.
    Drawing(u32),
}

struct Space {
    parent: Option<u32>,
    /// From the space around it. None for one that shows the plane from its side.
    into: Option<Flat>,
    /// See `space::Plane`.
    is_seen: bool,
}

/// Where the boxes of a page are, in the order in which they are painted.
#[derive(Default)]
pub struct Places {
    all: Vec<Place>,
    units: Vec<Unit>,
    rounds: Vec<Shape>,
    spaces: Vec<Space>,
    /// What those are made from, and how they stand among each other, where one of them is deep.
    transforms: Vec<Transform>,
    planes: Vec<Option<Plane>>,
    /// The area that each leaves of what is in it, and the one around it.
    clips: Vec<(Area, Option<u32>)>,
    /// The same of each `clip-path`, whose number has the bit `SHAPE`, with the space that it is in.
    shapes: Vec<(Cut, Option<u32>, Option<u32>)>,
    /// The space of what is fixed in the window, and what else a scroll moves.
    still: Option<u32>,
    scrolls: Scrolls,
    /// What the page was laid out as, the styles by which each box is where it is among the others, and the stamp of each element with one:
    /// see `Boxes::stamp`.
    of: Option<(BoxId, FragmentId)>,
    styles: HashMap<ShownId, Option<Arc<Style>>, Seeded>,
    stamps: HashMap<Ref<Node>, u64, Seeded>,
}

/// See `Places::shapes`.
const SHAPE: u32 = 1 << 31;

/// What a point lies in.
#[derive(Clone, Copy)]
pub struct At {
    pub element: Ref<Node>,
    /// See `Part::number`.
    pub part: u32,
    pub on: On,
}

/// Which part of the element that is.
#[derive(Clone, Copy)]
pub enum On {
    /// Its box, and where the point is in the space of that.
    Box(Unit, [f64; 2]),
    Text,
    /// An inline box or a line.
    Inline,
    /// The box of an `svg`, whose elements say themselves whether they are at the point.
    Drawing(Unit, [f64; 2]),
}

impl Area {
    /// All there is in a space.
    fn endless(space: Option<u32>) -> Area {
        Area {
            space,
            from: [f64::NEG_INFINITY; 2],
            to: [f64::INFINITY; 2],
        }
    }

    fn of(unit: Unit, by: Point, size: Point) -> Area {
        let from = [0, 1].map(|axis: usize| (unit.at[axis] + by[axis]).pixels());
        Area {
            space: unit.space.transform,
            from,
            to: [0, 1].map(|axis: usize| from[axis] + size[axis].pixels()),
        }
    }

    /// Where the point is in its space, if it is in it.
    fn holds(&self, spots: &[Option<Spot>]) -> Option<[f64; 2]> {
        let spot = spots[self.space.map_or(0, |of| of as usize + 1)]?;
        spot.meets(self).then_some(spot.point)
    }
}

/// The point in a space. As in Chrome 159 it is a square of a pixel with its corner there, whose corners are where the space has them:
/// HitTestLocation::Intersects.
#[derive(Clone, Copy)]
struct Spot {
    point: [f64; 2],
    corners: [[f64; 2]; 4],
}

impl Spot {
    fn new([x, y]: [f64; 2]) -> Spot {
        let corners = [[x, y], [x + 1.0, y], [x + 1.0, y + 1.0], [x, y + 1.0]];
        Spot {
            point: [x, y],
            corners,
        }
    }

    /// The same in a space in this one. None where the point is behind the eye in it.
    fn led(&self, map: &Flat, plane: Option<&Plane>) -> Option<Spot> {
        let is_before = |of: &[f64; 2]| plane.is_none_or(|plane| plane.is_before(*of));
        let point = Some(map.point(self.point)).filter(is_before)?;
        let corner = |of| Some(map.point(of)).filter(is_before).unwrap_or(point);
        Some(Spot {
            point,
            corners: self.corners.map(corner),
        })
    }

    fn meets(&self, of: &Area) -> bool {
        let ends = |axis: usize| {
            let all = self.corners.iter().map(|corner| corner[axis]);
            let from = all.clone().fold(f64::INFINITY, f64::min);
            [from, all.fold(f64::NEG_INFINITY, f64::max)]
        };
        let is_near = (0..2).all(|axis| {
            let [from, to] = ends(axis);
            to > of.from[axis] && from < of.to[axis]
        });
        let sides = (0..4).map(|at| (self.corners[at], self.corners[(at + 1) % 4]));
        let is_straight = sides.clone().all(|(a, b)| a[0] == b[0] || a[1] == b[1]);
        if !is_near || is_straight {
            return is_near;
        }
        // Which way around the corners go: a side has none of the area outside of it but where all of that is.
        let across = |[a, b]: [[f64; 2]; 2], p: [f64; 2]| {
            (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
        };
        let turn: f64 = sides.clone().map(|(a, b)| a[0] * b[1] - a[1] * b[0]).sum();
        let far = [
            of.from,
            [of.to[0], of.from[1]],
            of.to,
            [of.from[0], of.to[1]],
        ];
        !sides.into_iter().any(|(a, b)| {
            let is_outside = |p: &[f64; 2]| across([a, b], *p) * turn.signum() < 0.0;
            far.iter().all(is_outside)
        })
    }
}

impl Places {
    /// Walks over the boxes of a page.
    pub fn new(laid: Laid<'_>) -> Places {
        let mut places = Places::by(laid, Order::new);
        places.learn(laid);
        places
    }

    /// The same of one box that `order::drawn` gave, and what is in it.
    pub fn within(laid: Laid<'_>, unit: Unit) -> Places {
        Places::by(laid, |_| Order::of(unit))
    }

    fn by(laid: Laid<'_>, order: impl FnOnce(Laid<'_>) -> Order) -> Places {
        let mut places = Places::default();
        let (mut order, mut work) = (order(laid), Work::new(u32::MAX));
        while order.step(laid, &mut places, &mut work) {}
        let mut found = order.found;
        places.still = found.still;
        let spaces = found.transforms.iter().map(|of| Space {
            parent: of.parent,
            into: of.map.inverse(),
            is_seen: true,
        });
        places.spaces.extend(spaces);
        if found.is_deep {
            places.transforms = std::mem::take(&mut found.transforms);
            places.stand();
        }
        places.clips.extend(found.clips.iter().map(|clip| {
            let port = || clip.of.fragment(laid).port(clip.of.style(laid));
            let [corner, size] = match clip.to {
                ClipTo::Sides([left, top, right, bottom]) => {
                    [[left, top], [right - left, bottom - top]]
                }
                ClipTo::Port => port(),
            };
            let area = Area::of(clip.of, corner, size);
            (area, clip.parent)
        }));
        places.scrolls = Scrolls::of(laid, &mut found);
        places.of = laid.boxes.root.map(|root| (root, laid.run.fragment()));
        places
    }

    /// Whether it is that of these boxes as well, which others of the same layout were made for: a change of a colour moves none.
    pub fn is_of(&self, laid: Laid<'_>) -> bool {
        let is_alike = |id: ShownId, now: &Option<Arc<Style>>| match (self.styles.get(&id), now) {
            (Some(Some(was)), Some(now)) => Arc::ptr_eq(was, now) || was.is_placed_as(now),
            (Some(None) | None, None) => true,
            _ => false,
        };
        self.of.is_some()
            && self.of == laid.boxes.root.map(|root| (root, laid.run.fragment()))
            && self.changed(laid, is_alike)
    }

    /// Goes through what the boxes show now of the elements that a change reached since. Whether `is_so` says so of all.
    fn changed(
        &self,
        laid: Laid<'_>,
        mut is_so: impl FnMut(ShownId, &Option<Arc<Style>>) -> bool,
    ) -> bool {
        // A text is shown as the element is that it is in.
        let mut seen: HashSet<ShownId, Seeded> = HashSet::default();
        let mut open = vec![laid.boxes.first_shown];
        while let Some(id) = open.pop() {
            let is_new = || self.stamps.get(&id.of) != Some(&laid.boxes.stamp(id.of));
            if !is_new() || !seen.insert(id) {
                continue;
            }
            let shown = laid.boxes.shown(id);
            if !is_so(id, &shown.style) {
                return false;
            }
            open.extend(shown.kids.iter().flatten());
        }
        true
    }

    /// It is asked for these boxes from now on, whose it `is_of`.
    pub fn learn(&mut self, laid: Laid<'_>) {
        let mut all = Vec::new();
        self.changed(laid, |id, style| {
            all.push((id, style.clone()));
            true
        });
        for (id, style) in all {
            self.stamps.insert(id.of, laid.boxes.stamp(id.of));
            self.styles.insert(id, style);
        }
    }

    /// Makes it hold for the same boxes as they are scrolled now, unless what stands where has to be found again.
    pub fn follow(&mut self, laid: Laid<'_>) -> bool {
        let at = self.scrolls.at(laid.scrolled);
        let window = (laid.scrolled)(laid.document());
        if self.scrolls.is_nested() {
            return self.scrolls.is_at(&at, window);
        }
        let [corner, _] = laid.outside(laid.document()).port;
        let still = self.still.map(|still| (still, corner));
        for (space, by) in self.scrolls.shifts(&at, window).chain(still) {
            let by = Flat::shift(by.map(LayoutUnit::pixels));
            self.spaces[space as usize].into = by.inverse();
            if let Some(own) = self.transforms.get_mut(space as usize) {
                own.map = by;
            }
        }
        self.stand();
        true
    }

    /// Finds where the planes are that share a space.
    fn stand(&mut self) {
        let all = &self.transforms;
        let all = all
            .iter()
            .map(|of| (of.parent, of.map.in_space(), of.deep.as_deref()));
        self.planes = space::planes(all);
        for (number, (space, plane)) in (0..).zip(self.spaces.iter_mut().zip(&self.planes)) {
            let Some(plane) = plane else {
                continue;
            };
            space.is_seen = plane.is_seen;
            if plane.plane == number {
                space.parent = plane.outer;
                space.into = plane.whole.flat().inverse();
            }
        }
    }

    /// The places in the order in which they are seen at a point, which is this one in each space. The planes that share one are as near there as
    /// they are at the point, so the parts that they cut each other into need not be known.
    fn by_depth(&self, spots: &[Option<Spot>]) -> Vec<usize> {
        // The planes that each transform is in, the innermost last.
        let around: Vec<Vec<Plane>> = (0..self.planes.len())
            .map(|at| {
                let plane = |of: u32| self.planes[of as usize];
                let own = std::iter::successors(plane(at as u32), |of| plane(of.outer?));
                let mut own: Vec<Plane> = own.collect();
                own.reverse();
                own
            })
            .collect();
        let plane = |at: usize, level: usize| {
            let space = self.all[at].area.space?;
            around[space as usize].get(level)
        };
        let depth = |of: &Plane| {
            let spot = spots[of.plane as usize + 1];
            let point = spot.map_or(f64::NEG_INFINITY, |spot| of.depth(spot.point));
            if point.is_nan() {
                f64::NEG_INFINITY
            } else {
                point
            }
        };
        let mut all: Vec<usize> = (0..self.all.len()).collect();
        let mut open = vec![(0..all.len(), 0)];
        while let Some((range, level)) = open.pop() {
            let mut from = range.start;
            let by = |of: Option<&Plane>| of.map(|of| of.space);
            for own in all[range].chunk_by_mut(|a, b| by(plane(*a, level)) == by(plane(*b, level)))
            {
                let end = from + own.len();
                let first = from;
                from = end;
                if plane(own[0], level).is_none() {
                    continue;
                }
                let depth_of = |at: &usize| depth(plane(*at, level).expect("all are in the space"));
                own.sort_by(|a, b| depth_of(a).total_cmp(&depth_of(b)));
                let number = |at: usize| plane(at, level).map(|of| of.plane);
                let mut start = first;
                for of in own.chunk_by(|a, b| number(*a) == number(*b)) {
                    open.push((start..start + of.len(), level + 1));
                    start += of.len();
                }
            }
        }
        all
    }

    /// What each path pays that asks for it, whether this list was there or not: by what it holds, since the walk has more steps for styles that
    /// it outlives, as for an outline.
    pub fn work(&self) -> u64 {
        const EACH: u64 = 3;
        self.all.len() as u64 * EACH
    }

    /// Where a point of the page is in the space of an element's box, from the corner of that, whether it is on it or not. None where it has none,
    /// or shows its plane from the side.
    pub fn in_box(&self, element: Ref<Node>, point: [f64; 2], work: &mut Work) -> Option<[f64; 2]> {
        work.charge(self.all.len() as u64 / 8);
        let is_its = |place: &&Place| place.element == element && matches!(place.of, Of::Box(_));
        let Area { space, from, .. } = self.all.iter().find(is_its)?.area;
        let around = |of: &u32| self.spaces[*of as usize].parent;
        let mut spaces: Vec<u32> = std::iter::successors(space, around).collect();
        spaces.reverse();
        let mut all = spaces.iter().map(|of| self.spaces[*of as usize].into);
        let own = all.try_fold(point, |point, into| Some(into?.point(point)))?;
        Some([0, 1].map(|axis: usize| own[axis] - from[axis]))
    }

    /// What a point of the page lies in, the one on top first, of the elements that take it by their style: css-ui-4 §6 `pointer-events`
    /// among what says so. An element may come more than once.
    pub fn at<'a>(
        &'a self,
        laid: Laid<'a>,
        point: [f64; 2],
        takes: impl Fn(Ref<Node>, &Style) -> bool + 'a,
        work: &mut Work,
    ) -> impl Iterator<Item = At> {
        // A look at a place costs a small part of what the walk had with it.
        work.charge(self.all.len() as u64 / 8);
        let mut points = vec![Some(Spot::new(point))];
        for space in &self.spaces {
            let around = points[space.parent.map_or(0, |of| of as usize + 1)];
            let around = around.filter(|_| space.is_seen);
            let number = points.len() - 1;
            let plane = self.planes.get(number).and_then(Option::as_ref);
            let plane = plane.filter(|of| of.plane as usize == number);
            points.push(around.and_then(|spot| spot.led(&space.into?, plane)));
        }
        let order = (!self.planes.is_empty()).then(|| self.by_depth(&points));
        let all = (0..self.all.len()).rev();
        let all = all.map(move |at| &self.all[order.as_ref().map_or(at, |order| order[at])]);
        all.filter_map(move |place| {
            let point = place.area.holds(&points)?;
            if let Some(round) = place.round
                && !self.rounds[round as usize].is_met(point.map(|side| side as f32))
            {
                return None;
            }
            // What an element says takes a look at all that is around it, and few boxes are at the point.
            let shown = laid.boxes.shown(place.shown);
            let style = shown.style.as_deref()?;
            if !matches!(place.of, Of::Drawing(_)) && !takes(place.element, style) {
                return None;
            }
            let shape = |of: u32| self.shapes.get((of ^ SHAPE) as usize);
            let clip = |of: &u32| match shape(*of) {
                Some((_, _, around)) => *around,
                None => self.clips[*of as usize].1,
            };
            let mut around = std::iter::successors(place.clip, clip);
            around
                .all(|of| match shape(of) {
                    Some((shape, space, _)) => {
                        let point = points[space.map_or(0, |of| of as usize + 1)];
                        point.is_some_and(|spot| {
                            let point = spot.point.map(|side| side as f32);
                            match shape {
                                Cut::Shape(of) => of.holds(point),
                                Cut::Box(of) => of.is_met(point),
                                Cut::Named(_) => true,
                            }
                        })
                    }
                    None => self.clips[of as usize].0.holds(&points).is_some(),
                })
                .then(|| At {
                    element: place.element,
                    part: shown.number,
                    on: match place.of {
                        Of::Box(unit) => On::Box(self.units[unit as usize], point),
                        Of::Drawing(unit) => On::Drawing(self.units[unit as usize], point),
                        Of::Text => On::Text,
                        Of::Inline | Of::Line => On::Inline,
                    },
                })
        })
    }
}

/// Whether the box is that of an outermost `svg`.
fn is_drawing(laid: Laid<'_>, unit: Unit) -> bool {
    let of = laid.mem.get(unit.shown(laid).of);
    of.is_a(Kind::Element) && of.name() == QName::svg(Name::SVG)
}

impl Places {
    fn put_box(&mut self, laid: Laid<'_>, unit: Unit) {
        let style = unit.shown(laid).style.as_deref();
        let is_round = |style: &&Style| shape::is_round(style);
        let round = style.filter(is_round).map(|_| {
            self.rounds.push(Edges::of(laid, unit).rounded());
            self.rounds.len() as u32 - 1
        });
        self.all.push(Place {
            area: Area::of(unit, Point::default(), unit.fragment(laid).size),
            round,
            clip: unit.clip,
            element: unit.shown(laid).of,
            shown: unit.shown,
            of: Of::Box(self.units.len() as u32),
        });
        self.units.push(unit);
    }
}

impl Eye for Places {
    fn enter(&mut self, laid: Laid<'_>, _: &mut Found, unit: Unit) -> Option<Unit> {
        let style = unit.own_shown(laid).style.as_deref();
        let edges = || Edges::of(laid, unit);
        let cut = style.filter(|_| unit.part.is_none());
        let cut = cut.and_then(|style| shape::cut(style, edges));
        let clip = match cut {
            Some(of @ (Cut::Shape(_) | Cut::Box(_))) => {
                self.shapes.push((of, unit.space.transform, unit.clip));
                Some(SHAPE | (self.shapes.len() as u32 - 1))
            }
            _ => unit.clip,
        };
        // One that is not seen for its opacity is there for a pointer.
        Some(Unit { clip, ..unit })
    }

    fn block(&mut self, laid: Laid<'_>, _: &Found, unit: Unit) {
        // As in Chrome 159 an image is where it is painted, and a drawing where its background is, with its elements where they are.
        let content = &laid.contents.get(unit.of).content;
        if !matches!(content, Content::Replaced(..)) || is_drawing(laid, unit) {
            self.put_box(laid, unit);
        }
    }

    fn whole(&mut self, laid: Laid<'_>, _: &Found, unit: Unit) {
        if !is_drawing(laid, unit) {
            return self.put_box(laid, unit);
        }
        self.all.push(Place {
            area: Area::endless(unit.space.transform),
            round: None,
            clip: unit.clip,
            element: unit.shown(laid).of,
            shown: unit.shown,
            of: Of::Drawing(self.units.len() as u32),
        });
        self.units.push(unit);
    }

    fn line(&mut self, laid: Laid<'_>, unit: Unit, line: &Line) {
        let own = unit.shown(laid);
        let [start, end] = line.span;
        self.all.push(Place {
            area: Area::of(unit, [start, line.top], [end - start, line.height]),
            round: None,
            clip: unit.clip,
            element: own.of,
            // An anonymous box is of the element around it.
            shown: match own.style.is_some() {
                true => unit.shown,
                false => ShownId {
                    of: own.of,
                    part: 0,
                },
            },
            of: Of::Line,
        });
    }

    /// It is of what it stands behind.
    fn ellipsis(&mut self, laid: Laid<'_>, _: &Found, own: &Lines, line: &Line) {
        let Some(ellipsis) = &line.ellipsis else {
            return;
        };
        let piece = Piece {
            at: [ellipsis.left, line.top],
            size: [ellipsis.width, line.height],
            ..line.pieces[ellipsis.behind as usize]
        };
        self.put_piece(laid, own.unit, &piece);
    }

    fn piece(&mut self, laid: Laid<'_>, _: &Found, of: PieceOf<'_>, _: &mut Work) {
        self.put_piece(laid, of.own.unit, of.piece);
    }
}

impl Places {
    fn put_piece(&mut self, laid: Laid<'_>, unit: Unit, piece: &Piece) {
        let shown = unit.shown(laid).kids[piece.item as usize];
        let shown = shown.expect("what is seen says how");
        let r = laid.boxes.shown(shown).of;
        let of_text = laid.mem.get(r).is_a(Kind::Text);
        self.all.push(Place {
            area: Area::of(unit, piece.at, piece.size),
            round: None,
            clip: unit.clip,
            element: if of_text { laid.mem.get(r).parent() } else { r },
            shown,
            of: match piece.shows {
                Shows::Text(..) | Shows::Hyphen(_) => Of::Text,
                _ => Of::Inline,
            },
        });
    }
}
