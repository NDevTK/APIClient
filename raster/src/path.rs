//! Shapes: points, the contours of a path, and what a fill asks of one.

use crate::curve;
use crate::matrix::Matrix;
use std::ops::{Add, Mul, Neg, Sub};

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

impl Point {
    pub const fn new(x: f32, y: f32) -> Point {
        Point { x, y }
    }

    /// With its axes in each other's place.
    pub(crate) fn turned(self) -> Point {
        Point::new(self.y, self.x)
    }

    pub(crate) fn to(self, other: Point) -> Point {
        other - self
    }

    /// By the square of its length.
    pub(crate) fn squared(self) -> f32 {
        self.dot(self)
    }

    pub(crate) fn cross(self, other: Point) -> f32 {
        self.x * other.y - self.y * other.x
    }

    pub(crate) fn dot(self, other: Point) -> f32 {
        self.x * other.x + self.y * other.y
    }

    pub(crate) fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }
}

impl Add for Point {
    type Output = Point;

    fn add(self, other: Point) -> Point {
        Point::new(self.x + other.x, self.y + other.y)
    }
}

impl Sub for Point {
    type Output = Point;

    fn sub(self, other: Point) -> Point {
        Point::new(self.x - other.x, self.y - other.y)
    }
}

impl Neg for Point {
    type Output = Point;

    fn neg(self) -> Point {
        Point::new(-self.x, -self.y)
    }
}

impl Mul<f32> for Point {
    type Output = Point;

    fn mul(self, by: f32) -> Point {
        Point::new(self.x * by, self.y * by)
    }
}

/// A rectangle by its sides.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Rect {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl Rect {
    /// What is the other one together with any.
    pub(crate) const NOTHING: Rect = Rect::new(
        f32::INFINITY,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::NEG_INFINITY,
    );

    pub const fn new(left: f32, top: f32, right: f32, bottom: f32) -> Rect {
        Rect {
            left,
            top,
            right,
            bottom,
        }
    }

    /// The one with these two corners.
    pub fn of(a: Point, b: Point) -> Rect {
        Rect::new(a.x.min(b.x), a.y.min(b.y), a.x.max(b.x), a.y.max(b.y))
    }

    pub fn is_empty(self) -> bool {
        !(self.left < self.right && self.top < self.bottom)
    }

    /// Where a matrix has its corners, in the order in which they are around it.
    pub(crate) fn corners(self, matrix: &Matrix) -> [Point; 4] {
        [
            (self.left, self.top),
            (self.right, self.top),
            (self.right, self.bottom),
            (self.left, self.bottom),
        ]
        .map(|(x, y)| matrix.map(Point::new(x, y)))
    }

    /// The smallest around both.
    pub fn with(self, other: Rect) -> Rect {
        Rect {
            left: self.left.min(other.left),
            top: self.top.min(other.top),
            right: self.right.max(other.right),
            bottom: self.bottom.max(other.bottom),
        }
    }

    pub fn meet(self, other: Rect) -> Rect {
        Rect {
            left: self.left.max(other.left),
            top: self.top.max(other.top),
            right: self.right.min(other.right),
            bottom: self.bottom.min(other.bottom),
        }
    }

    /// The least one of whole pixels around it.
    pub fn outside(self) -> Area {
        Area {
            left: self.left.floor() as i32,
            top: self.top.floor() as i32,
            right: self.right.ceil() as i32,
            bottom: self.bottom.ceil() as i32,
        }
    }
}

/// A rectangle of whole pixels.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Area {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Area {
    pub fn width(self) -> i32 {
        self.right.saturating_sub(self.left)
    }

    pub fn height(self) -> i32 {
        self.bottom.saturating_sub(self.top)
    }

    pub fn is_empty(self) -> bool {
        self.left >= self.right || self.top >= self.bottom
    }

    /// The one that goes so far beyond each of its sides.
    pub(crate) fn wider(self, by: i32) -> Area {
        Area {
            left: self.left.saturating_sub(by),
            top: self.top.saturating_sub(by),
            right: self.right.saturating_add(by),
            bottom: self.bottom.saturating_add(by),
        }
    }

    pub fn shifted(self, x: i32, y: i32) -> Area {
        Area {
            left: self.left.saturating_add(x),
            top: self.top.saturating_add(y),
            right: self.right.saturating_add(x),
            bottom: self.bottom.saturating_add(y),
        }
    }

    /// The smallest around both.
    pub fn with(self, other: Area) -> Area {
        Area {
            left: self.left.min(other.left),
            top: self.top.min(other.top),
            right: self.right.max(other.right),
            bottom: self.bottom.max(other.bottom),
        }
    }

    pub fn meet(self, other: Area) -> Area {
        Area {
            left: self.left.max(other.left),
            top: self.top.max(other.top),
            right: self.right.min(other.right),
            bottom: self.bottom.min(other.bottom),
        }
    }
}

impl From<Area> for Rect {
    fn from(of: Area) -> Rect {
        Rect::new(
            of.left as f32,
            of.top as f32,
            of.right as f32,
            of.bottom as f32,
        )
    }
}

/// Which parts of the plane a path holds, by how often it winds around them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Rule {
    NonZero,
    EvenOdd,
}

/// Across and down, of the corners from the upper left one on as the clock goes.
pub type Radii = [[f32; 2]; 4];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Step {
    Move(Point),
    Line(Point),
    Quadratic([Point; 2]),
    Conic([Point; 2], f32),
    Cubic([Point; 3]),
    Close,
}

impl Step {
    pub(crate) fn points(&self) -> &[Point] {
        match self {
            Step::Move(p) | Step::Line(p) => std::slice::from_ref(p),
            Step::Quadratic(p) | Step::Conic(p, _) => p,
            Step::Cubic(p) => p,
            Step::Close => &[],
        }
    }
}

/// What a contour is made of.
pub enum Piece {
    Line([Point; 2]),
    Quadratic([Point; 3]),
    Cubic([Point; 4]),
}

/// Contours. Each begins with a `Move`.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Path {
    steps: Vec<Step>,
    /// Where the contour began that a step goes on with.
    from: Point,
    /// Whether the next step needs a contour first.
    is_closed: bool,
    /// Whether it was made as one convex contour, which its points, being rounded, may not show.
    pub(crate) is_known_convex: bool,
}

impl Path {
    pub fn new() -> Path {
        Path::default()
    }

    pub fn rect(r: Rect) -> Path {
        let mut path = Path::new();
        path.add_rect(r);
        path
    }

    pub fn add_rect(&mut self, r: Rect) {
        self.move_to(Point::new(r.left, r.top));
        self.line_to(Point::new(r.right, r.top));
        self.line_to(Point::new(r.right, r.bottom));
        self.line_to(Point::new(r.left, r.bottom));
        self.close();
    }

    pub fn move_to(&mut self, p: Point) {
        (self.from, self.is_closed) = (p, false);
        self.is_known_convex = false;
        self.steps.push(Step::Move(p));
    }

    pub fn close(&mut self) {
        if !self.is_closed && !self.steps.is_empty() {
            self.is_closed = true;
            self.steps.push(Step::Close);
        }
    }

    /// Goes on with the contour, or behind a closed one with a new one from where that began.
    pub fn go(&mut self, step: Step) {
        debug_assert!(!matches!(step, Step::Move(_) | Step::Close));
        if self.is_closed || self.steps.is_empty() {
            self.move_to(self.from);
        }
        self.steps.push(step);
    }

    pub fn line_to(&mut self, p: Point) {
        self.go(Step::Line(p));
    }

    /// Where the contour is so far.
    pub fn last(&self) -> Option<Point> {
        self.points().last()
    }

    /// Has the last step end elsewhere.
    pub(crate) fn set_last(&mut self, to: Point) {
        match self.steps.last_mut() {
            Some(
                Step::Move(p)
                | Step::Line(p)
                | Step::Quadratic([_, p])
                | Step::Conic([_, p], _)
                | Step::Cubic([_, _, p]),
            ) => {
                *p = to;
            }
            Some(Step::Close) | None => debug_assert!(false, "a contour that goes on has a point"),
        }
    }

    pub fn add(&mut self, other: &Path) {
        if !other.steps.is_empty() {
            self.steps.extend_from_slice(&other.steps);
            (self.from, self.is_closed) = (other.from, other.is_closed);
            self.is_known_convex = false;
        }
    }

    pub fn mapped(&self, matrix: &Matrix) -> Path {
        let of = |p: &Point| matrix.map(*p);
        let steps = self.steps.iter().map(|step| match step {
            Step::Move(p) => Step::Move(of(p)),
            Step::Line(p) => Step::Line(of(p)),
            Step::Quadratic(p) => Step::Quadratic(p.map(|p| of(&p))),
            Step::Conic(p, w) => Step::Conic(p.map(|p| of(&p)), *w),
            Step::Cubic(p) => Step::Cubic(p.map(|p| of(&p))),
            Step::Close => Step::Close,
        });
        Path {
            steps: steps.collect(),
            from: matrix.map(self.from),
            is_closed: self.is_closed,
            is_known_convex: self.is_known_convex && matrix.is_straight(),
        }
    }

    pub fn steps(&self) -> &[Step] {
        &self.steps
    }

    pub(crate) fn points(&self) -> impl Iterator<Item = Point> + '_ {
        self.steps.iter().flat_map(|step| step.points()).copied()
    }

    /// The rectangle around all its points; none if it has none or one of them has no place.
    pub fn bounds(&self) -> Option<Rect> {
        let first = self.points().next()?;
        let mut all = Rect::of(first, first);
        for p in self.points() {
            if !p.is_finite() {
                return None;
            }
            all = Rect::new(
                all.left.min(p.x),
                all.top.min(p.y),
                all.right.max(p.x),
                all.bottom.max(p.y),
            );
        }
        Some(all)
    }

    /// The least rectangle around what it goes along: SkPath::computeTightBounds.
    pub fn tight_bounds(&self) -> Option<Rect> {
        self.bounds()?;
        let mut all: Option<Rect> = None;
        let mut take = |p: Point| {
            let of = all.unwrap_or(Rect::of(p, p));
            all = Some(Rect::new(
                of.left.min(p.x),
                of.top.min(p.y),
                of.right.max(p.x),
                of.bottom.max(p.y),
            ));
        };
        // Where a curve turns along both axes, it is cut twice.
        self.pieces(|piece| match piece {
            Piece::Line(p) => p.into_iter().for_each(&mut take),
            Piece::Quadratic(p) => {
                let turned = p.map(Point::turned);
                curve::turns_of_quadratic(p, |p| [p[0], p[2]].into_iter().for_each(&mut take));
                curve::turns_of_quadratic(turned, |p| {
                    [p[0], p[2]].into_iter().for_each(|p| take(p.turned()));
                });
            }
            Piece::Cubic(p) => {
                let turned = p.map(Point::turned);
                curve::turns_of_cubic(p, |p| [p[0], p[3]].into_iter().for_each(&mut take));
                curve::turns_of_cubic(turned, |p| {
                    [p[0], p[3]].into_iter().for_each(|p| take(p.turned()));
                });
            }
        });
        all
    }

    /// Gives the pieces of every contour, each closed and none a conic.
    pub(crate) fn pieces(&self, mut give: impl FnMut(Piece)) {
        let (mut from, mut at) = (Point::default(), Point::default());
        let mut is_open = false;
        for step in &self.steps {
            match *step {
                Step::Move(p) => {
                    if is_open {
                        give(Piece::Line([at, from]));
                    }
                    (from, at, is_open) = (p, p, false);
                    continue;
                }
                Step::Close => {
                    if is_open {
                        give(Piece::Line([at, from]));
                    }
                    (at, is_open) = (from, false);
                    continue;
                }
                Step::Line(p) => give(Piece::Line([at, p])),
                Step::Quadratic([b, c]) => give(Piece::Quadratic([at, b, c])),
                Step::Conic([b, c], weight) => {
                    curve::quadratics_of_conic([at, b, c], weight, |p| give(Piece::Quadratic(p)));
                }
                Step::Cubic([b, c, d]) => give(Piece::Cubic([at, b, c, d])),
            }
            at = *step.points().last().expect("a step that draws has its end");
            is_open = true;
        }
        if is_open {
            give(Piece::Line([at, from]));
        }
    }

    /// Without the contours at its end that have no step.
    pub(crate) fn drawn(&self) -> &[Step] {
        let is_drawn = |step: &Step| !matches!(step, Step::Move(_));
        let end = self.steps.iter().rposition(is_drawn);
        &self.steps[..end.map_or(0, |end| end + 1)]
    }

    /// Whether it is known to be one convex contour, as `SkPathPriv::ComputeConvexity` finds it.
    pub(crate) fn is_convex(&self) -> bool {
        if self.is_known_convex {
            return true;
        }
        let steps = self.drawn();
        let points = || steps.iter().flat_map(|step| step.points()).copied();
        if turns_too_often(points()) {
            return false;
        }
        let mut hull = Hull::default();
        let mut contours = 0;
        for step in steps {
            if contours == 0 {
                match step {
                    Step::Move(p) => hull.begin(*p),
                    _ => contours = 1,
                }
            }
            match (contours, step) {
                (0, _) => {}
                (1, Step::Close | Step::Move(_)) => {
                    if !hull.close() {
                        return false;
                    }
                    contours = 2;
                }
                (1, step) => {
                    if !step.points().iter().all(|p| hull.add(*p)) {
                        return false;
                    }
                }
                (_, Step::Move(_)) => {}
                _ => return false,
            }
        }
        if contours == 1 && !hull.close() {
            return false;
        }
        hull.turn != 0.0 || hull.reversals < 3
    }

    /// Without the contours at its beginning that are a line without length, which SkPath::isRect looks past.
    pub(crate) fn behind_points(&self) -> Path {
        let (mut first, mut at) = (0, Point::default());
        for (index, step) in self.steps.iter().enumerate() {
            match step {
                Step::Move(p) => (first, at) = (index, *p),
                Step::Line(p) if *p == at => {}
                _ => break,
            }
        }
        Path {
            steps: self.steps[first..].to_vec(),
            ..Path::default()
        }
    }

    /// The rectangle that it is, whose sides are along the axes.
    pub(crate) fn as_rect(&self) -> Option<Rect> {
        let mut corners = Vec::with_capacity(5);
        let mut is_ended = false;
        for step in self.drawn() {
            match step {
                Step::Move(p) if corners.is_empty() => corners.push(*p),
                Step::Line(p) if !is_ended && !corners.is_empty() => corners.push(*p),
                Step::Close if !is_ended => is_ended = true,
                _ => return None,
            }
        }
        corners.push(*corners.first()?);
        // Those where the direction stays say nothing.
        let mut sides: Vec<(Point, Point)> = Vec::new();
        for pair in corners.windows(2) {
            let v = pair[0].to(pair[1]);
            if v == Point::default() {
                continue;
            }
            if v.x != 0.0 && v.y != 0.0 || !v.is_finite() {
                return None;
            }
            match sides.last_mut() {
                Some((from, to)) if goes_on(from.to(*to), v) => *to = pair[1],
                _ => sides.push((pair[0], pair[1])),
            }
        }
        if sides.len() == 5 && goes_on(sides[4].0.to(sides[4].1), sides[0].0.to(sides[0].1)) {
            sides[0].0 = sides[4].0;
            sides.pop();
        }
        let [a, b, c, d] = sides[..] else {
            return None;
        };
        let is_back = |a: (Point, Point), b: (Point, Point)| a.0.to(a.1).dot(b.0.to(b.1)) < 0.0;
        (is_back(a, c) && is_back(b, d)).then(|| Rect::of(a.1, c.1))
    }
}

/// Whether a side along an axis goes on in the same direction.
fn goes_on(a: Point, b: Point) -> bool {
    a.cross(b) == 0.0 && a.dot(b) > 0.0
}

/// Whether the points change their direction along an axis more than three times, so that no convex contour goes through them.
fn turns_too_often(points: impl Iterator<Item = Point> + Clone) -> bool {
    if points.clone().count() <= 3 {
        return false;
    }
    let (mut x, mut y) = ((None, 0), (None, 0));
    let first = points.clone().next();
    let ends = points.clone().skip(1).chain(first);
    for (from, to) in points.zip(ends) {
        let v = from.to(to);
        if v == Point::default() {
            continue;
        }
        if !v.is_finite() {
            return true;
        }
        for (sign, last) in [(v.x < 0.0, &mut x), (v.y < 0.0, &mut y)] {
            if last.0 != Some(sign) {
                *last = (Some(sign), last.1 + 1);
            }
            if last.1 > 3 {
                return true;
            }
        }
    }
    false
}

/// Goes along one contour and looks whether it turns to one side only.
#[derive(Default)]
struct Hull {
    first: Point,
    last: Point,
    out: Point,
    along: Point,
    /// The sign of the side, or 0.
    turn: f32,
    reversals: u32,
}

impl Hull {
    fn begin(&mut self, p: Point) {
        (self.first, self.last, self.turn) = (p, p, 0.0);
    }

    fn add(&mut self, p: Point) -> bool {
        if self.last == p {
            return true;
        }
        let v = self.last.to(p);
        if self.first == self.last && self.turn == 0.0 && self.along == Point::default() {
            (self.along, self.out) = (v, v);
        } else if !self.turns(v) {
            return false;
        }
        self.last = p;
        true
    }

    fn turns(&mut self, v: Point) -> bool {
        let cross = self.along.cross(v);
        if !cross.is_finite() {
            return false;
        }
        if cross == 0.0 {
            if self.along.dot(v) < 0.0 {
                self.along = v;
                self.reversals += 1;
                return self.reversals < 3;
            }
            return true;
        }
        if self.turn != 0.0 && self.turn != cross.signum() {
            return false;
        }
        (self.turn, self.along) = (cross.signum(), v);
        true
    }

    fn close(&mut self) -> bool {
        self.add(self.first) && self.turns(self.out)
    }
}
