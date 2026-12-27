//! The outline of a line drawn along a path, as Skia has it: `SkStroke.cpp` with the caps and joins of `SkStrokerPriv.cpp`.

use crate::bend::{self, Curve};
use crate::curve::unit_roots;
use crate::matrix::{Matrix, NEARLY};
use crate::path::{Path, Point, Rect, Step};
use std::f32::consts::{FRAC_1_SQRT_2, SQRT_2};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Cap {
    #[default]
    Butt,
    Round,
    Square,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Join {
    #[default]
    Miter,
    Round,
    Bevel,
}

/// How the line is drawn.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Pen {
    pub width: f32,
    pub cap: Cap,
    pub join: Join,
    /// How many times its width a corner may be long before it is cut.
    pub limit: f32,
}

impl Pen {
    /// Whether the corners of a rectangle are not cut.
    pub(crate) fn has_corners(&self) -> bool {
        self.join == Join::Miter && self.limit >= SQRT_2
    }
}

/// The length that `v` is given; none where it has no direction.
fn sized(v: Point, length: f32) -> Option<Point> {
    let (x, y) = (f64::from(v.x), f64::from(v.y));
    let by = f64::from(length) / (x * x + y * y).sqrt();
    let v = Point::new((x * by) as f32, (y * by) as f32);
    (v.is_finite() && v != Point::default()).then_some(v)
}

fn turned_back(v: Point) -> Point {
    Point::new(v.y, -v.x)
}

fn turned_on(v: Point) -> Point {
    Point::new(-v.y, v.x)
}

fn has_way(v: Point) -> bool {
    v.is_finite() && v != Point::default()
}

/// Square of the distance to the part of a line from `from` along `way`, or to its beginning where the point is beside that.
fn off_line(p: Point, from: Point, way: Point) -> f32 {
    let t = way.dot(p - from) / way.squared();
    if (0.0..=1.0).contains(&t) {
        (from + way * t - p).squared()
    } else {
        (p - from).squared()
    }
}

/// The same, whose part ends at a point.
fn off_part(p: Point, from: Point, to: Point) -> f32 {
    let way = to - from;
    let t = way.dot(p - from) / way.squared();
    if (0.0..=1.0).contains(&t) {
        (from * (1.0 - t) + to * t - p).squared()
    } else {
        (p - from).squared()
    }
}

/// Whether the points are on one line, as near as `slack` of the square of what the two outermost are apart.
fn are_in_line(p: &[Point], slack: f32) -> bool {
    let (mut most, mut ends) = (-1.0, (0, 0));
    for from in 0..p.len() {
        for to in from + 1..p.len() {
            let v = p[to] - p[from];
            let size = v.x.abs().max(v.y.abs());
            if most < size {
                (most, ends) = (size, (from, to));
            }
        }
    }
    let slack = most * most * slack;
    let mut inner = (0..p.len()).filter(|at| *at != ends.0 && *at != ends.1);
    inner.all(|at| off_part(p[at], p[ends.0], p[ends.1]) <= slack)
}

/// What is to be drawn in place of a curve that is none.
enum Reduced {
    Curve,
    Line,
    /// It goes on past its ends: these are where it goes back.
    Back(Vec<Point>),
}

fn reduced(curve: &Curve) -> Reduced {
    match curve {
        Curve::Quadratic(p) | Curve::Conic(p, _) => {
            if p[0] == p[1] || p[1] == p[2] {
                return Reduced::Line;
            }
            if !are_in_line(p, 0.000_005) {
                return Reduced::Curve;
            }
            let t = bend::bends_most_quadratic(*p);
            if t.is_nan() || t == 0.0 || t == 1.0 && matches!(curve, Curve::Quadratic(_)) {
                return Reduced::Line;
            }
            Reduced::Back(vec![curve.at(t)])
        }
        Curve::Cubic(p) => {
            let same = [0, 1, 2].map(|at| usize::from(!has_way(p[at + 1] - p[at])));
            if same.iter().sum::<usize>() >= 2 {
                return Reduced::Line;
            }
            if !are_in_line(p, 0.000_01) {
                return Reduced::Curve;
            }
            let turns = bend::bends_most_cubic(*p).into_iter();
            let turns = turns.filter(|t| 0.0 < *t && *t < 1.0).map(|t| curve.at(t));
            let turns: Vec<Point> = turns.filter(|at| *at != p[0] && *at != p[3]).collect();
            match turns.is_empty() {
                true => Reduced::Line,
                false => Reduced::Back(turns),
            }
        }
    }
}

/// Which side of the path.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Side {
    Outer,
    Inner,
}

/// A quadratic curve that is to stand for the part of a side beside the curve from one place to another.
#[derive(Clone, Copy)]
struct Part {
    from: f32,
    to: f32,
    start: Option<(Point, Point)>,
    end: Option<(Point, Point)>,
}

impl Part {
    fn middle(&self) -> f32 {
        (self.from + self.to) * 0.5
    }

    fn halves(&self) -> [Option<Part>; 2] {
        let middle = self.middle();
        let first = Part {
            to: middle,
            end: None,
            ..*self
        };
        let second = Part {
            from: middle,
            start: None,
            ..*self
        };
        [first, second].map(|part| {
            let middle = part.middle();
            (part.from < middle && middle < part.to).then_some(part)
        })
    }
}

/// How well one would.
enum Fit {
    Curve(Point),
    Line,
    /// As a line, but its ends go opposite ways.
    Opposite,
    Not,
}

/// How often a part is cut in halves: a quadratic curve or a conic, a cubic one, and one whose tangents were not found to meet.
const MOST_CUTS: [usize; 3] = [16, 24, 15];

struct Stroker {
    radius: f32,
    /// The least sine of half an angle whose corner is not cut.
    least: f32,
    /// How many pixels a unit of the path is, and how many units a side may be off.
    scale: f32,
    slack: f32,
    cap: Cap,
    join: Join,
    outer: Path,
    inner: Path,
    /// A circle at each place where a curve goes back.
    cusps: Path,
    /// Of the contour: where it begins, and its first normals, both once it has a segment.
    from: Point,
    first: Option<(Point, Point)>,
    at: Point,
    /// The normals at its end: of the pen's radius, and of length one.
    normal: Point,
    unit: Point,
    /// Whether a line ends there.
    is_line: bool,
    is_begun: bool,
    has_joined: bool,
    /// How many steps `outer` had where the contour began.
    before: usize,
}

impl Stroker {
    fn new(pen: &Pen, scale: f32) -> Stroker {
        let is_cut = pen.join == Join::Miter && pen.limit <= 1.0;
        Stroker {
            radius: pen.width / 2.0,
            least: 1.0 / pen.limit,
            scale,
            slack: 1.0 / (scale * 4.0),
            cap: pen.cap,
            join: if is_cut { Join::Bevel } else { pen.join },
            outer: Path::new(),
            inner: Path::new(),
            cusps: Path::new(),
            from: Point::default(),
            first: None,
            at: Point::default(),
            normal: Point::default(),
            unit: Point::default(),
            is_line: false,
            is_begun: false,
            has_joined: false,
            before: 0,
        }
    }

    /// The normals of a way: of the pen's radius, and of length one.
    fn normals(&self, way: Point) -> Option<(Point, Point)> {
        let unit = turned_back(sized(way, 1.0)?);
        Some((unit * self.radius, unit))
    }

    fn move_to(&mut self, p: Point) {
        self.finish(false, false);
        (self.from, self.at) = (p, p);
        (self.is_begun, self.has_joined) = (true, false);
    }

    /// The normals at the beginning of a segment, joined to the one before; none where it has no length and no caps show it.
    fn join_to(&mut self, p: Point, is_line: bool) -> Option<(Point, Point)> {
        let way = (p - self.at) * self.scale;
        let normals = match self.normals(way) {
            Some(normals) => normals,
            None if self.cap == Cap::Butt => return None,
            None => (Point::new(self.radius, 0.0), Point::new(1.0, 0.0)),
        };
        if self.first.is_none() {
            self.first = Some(normals);
            self.outer.move_to(self.at + normals.0);
            self.inner.move_to(self.at - normals.0);
        } else {
            self.join_with(normals.1, is_line);
        }
        self.is_line = is_line;
        Some(normals)
    }

    fn ended(&mut self, p: Point, (normal, unit): (Point, Point)) {
        self.has_joined = true;
        (self.at, self.normal, self.unit) = (p, normal, unit);
    }

    /// `goes_on` says whether a later step of the contour has a length.
    fn line_to(&mut self, p: Point, goes_on: impl FnOnce() -> bool) {
        let v = self.at - p;
        let is_tiny = v.x.abs() <= NEARLY * self.slack && v.y.abs() <= NEARLY * self.slack;
        if is_tiny && (self.cap == Cap::Butt || self.has_joined || goes_on()) {
            return;
        }
        if let Some(normals) = self.join_to(p, true) {
            self.outer.line_to(p + normals.0);
            self.inner.line_to(p - normals.0);
            self.ended(p, normals);
        }
    }

    fn curve_to(&mut self, curve: Curve) {
        let (end, first, last) = match curve {
            Curve::Quadratic([a, b, c]) | Curve::Conic([a, b, c], _) => (c, (a, b), (b, c)),
            Curve::Cubic([a, b, c, d]) => {
                let first = if has_way(b - a) { b } else { c };
                let last = if has_way(d - c) { c } else { b };
                (d, (a, first), (last, d))
            }
        };
        match reduced(&curve) {
            Reduced::Curve => {}
            Reduced::Line => return self.line_to(end, || false),
            Reduced::Back(turns) => {
                let join = self.join;
                for (at, turn) in turns.into_iter().chain([end]).enumerate() {
                    if at > 0 {
                        self.join = Join::Round;
                    }
                    self.line_to(turn, || false);
                }
                self.join = join;
                return;
            }
        }
        debug_assert!(first.0 == self.at, "a curve begins where the path is");
        let Some(normals) = self.join_to(first.1, false) else {
            return self.line_to(end, || false);
        };
        let mut places = vec![0.0];
        if let Curve::Cubic(p) = curve {
            let (count, turns) = bend::inflections(p);
            places.extend(&turns[..count]);
        }
        places.push(1.0);
        for pair in places.windows(2) {
            for side in [Side::Outer, Side::Inner] {
                self.beside(&curve, side, pair[0], pair[1]);
            }
        }
        if let Curve::Cubic(p) = curve
            && let Some(t) = bend::cusp(p)
        {
            let (at, by) = (curve.at(t), self.radius);
            let around = Rect::new(at.x - by, at.y - by, at.x + by, at.y + by);
            self.cusps.add_oval(around);
        }
        let last = self.normals(last.1 - last.0).unwrap_or(normals);
        self.ended(end, last);
    }

    /// Adds quadratic curves and lines that go along one side of a part of the curve.
    fn beside(&mut self, curve: &Curve, side: Side, from: f32, to: f32) {
        let whole = Part {
            from,
            to,
            start: None,
            end: None,
        };
        // Whether the tangents of a part were found to meet, from which on that is not asked again.
        let mut do_meet = !matches!(curve, Curve::Cubic(_));
        // The parts that are left, the next one last, and how often each was cut.
        let mut left = vec![(whole, 0)];
        while let Some((mut part, cuts)) = left.pop() {
            let start = *part
                .start
                .get_or_insert_with(|| self.ray(curve, side, part.from));
            let end = *part
                .end
                .get_or_insert_with(|| self.ray(curve, side, part.to));
            let line = Step::Line(end.0);
            let mut step = None;
            if !do_meet {
                let fit = self.meeting(start, end);
                do_meet = matches!(fit, Fit::Curve(_));
                let is_short = || (start.0 - end.0).squared() <= self.slack * self.slack;
                if matches!(fit, Fit::Line | Fit::Opposite) || !do_meet && is_short() {
                    let middle = self.ray(curve, side, part.middle()).0;
                    if off_part(middle, start.0, end.0) < self.slack * self.slack {
                        step = Some(line);
                    }
                }
            }
            if do_meet {
                step = match self.fit(curve, side, &part, start, end) {
                    Fit::Curve(control) => Some(Step::Quadratic([control, end.0])),
                    Fit::Line => Some(line),
                    Fit::Opposite if !matches!(curve, Curve::Cubic(_)) => Some(line),
                    Fit::Opposite | Fit::Not => None,
                };
            }
            if step.is_none() && !end.0.is_finite() {
                return;
            }
            let most = match curve {
                Curve::Cubic(_) => MOST_CUTS[if do_meet { 1 } else { 2 }],
                _ => MOST_CUTS[0],
            };
            let to = match side {
                Side::Outer => &mut self.outer,
                Side::Inner => &mut self.inner,
            };
            if let Some(step) = step {
                to.go(step);
                continue;
            }
            match part.halves() {
                [Some(first), Some(second)] if cuts < most => {
                    left.push((second, cuts + 1));
                    left.push((first, cuts + 1));
                }
                // It gets no nearer.
                _ => to.go(line),
            }
        }
    }

    /// The point of a side beside the curve, and which way the side goes there.
    fn ray(&self, curve: &Curve, side: Side, t: f32) -> (Point, Point) {
        let at = curve.at(t);
        let mut way = curve.way(t);
        if way == Point::default() {
            way = match *curve {
                Curve::Quadratic([a, _, c]) | Curve::Conic([a, _, c], _) => c - a,
                Curve::Cubic(p) => way_at_stop(p, t),
            };
        }
        let way = sized(way, self.radius).unwrap_or(Point::new(self.radius, 0.0));
        let off = match side {
            Side::Outer => turned_back(way),
            Side::Inner => turned_on(way),
        };
        (at + off, way)
    }

    /// Where the tangents at both ends of a part meet.
    fn meeting(&self, start: (Point, Point), end: (Point, Point)) -> Fit {
        let ((from, a), (to, b)) = (start, end);
        let line = || match a.dot(b) < 0.0 {
            true => Fit::Opposite,
            false => Fit::Line,
        };
        let under = a.cross(b);
        if under == 0.0 || !under.is_finite() {
            return line();
        }
        let v = from - to;
        let (first, second) = (b.cross(v), a.cross(v));
        if (first >= 0.0) == (second >= 0.0) {
            let off = off_line(from, to, b).max(off_line(to, from, a));
            return match off <= self.slack * self.slack {
                true => Fit::Line,
                false => Fit::Not,
            };
        }
        let along = first / under;
        match along > along - 1.0 {
            true => Fit::Curve(from + a * along),
            false => line(),
        }
    }

    fn fit(
        &self,
        curve: &Curve,
        side: Side,
        part: &Part,
        start: (Point, Point),
        end: (Point, Point),
    ) -> Fit {
        let control = match self.meeting(start, end) {
            Fit::Curve(control) => control,
            other => return other,
        };
        let own = [start.0, control, end.0];
        let t = part.middle();
        let (beside, on) = (self.ray(curve, side, t).0, curve.at(t));
        let is_near = |p: Point, by: f32| (beside - p).squared() <= by * by;
        let is_good = is_near(bend::on_quadratic(own, 0.5), self.slack) || {
            let is_in = self.is_in_bounds(own, beside);
            let hits = is_in.then(|| hits(beside, on, own));
            hits.and_then(|(count, at)| (count == 1).then_some(at[0]))
                .is_some_and(|t| {
                    let slack = self.slack * (1.0 - (t - 0.5).abs() * 2.0);
                    is_near(bend::on_quadratic(own, t), slack)
                })
        };
        match is_good && !is_sharp(own) {
            true => Fit::Curve(control),
            false => Fit::Not,
        }
    }

    fn is_in_bounds(&self, own: [Point; 3], p: Point) -> bool {
        let of = |axis: fn(Point) -> f32| {
            let [a, b, c] = own.map(axis);
            let v = axis(p);
            v + self.slack >= a.min(b).min(c) && v - self.slack <= a.max(b).max(c)
        };
        of(|p| p.x) && of(|p| p.y)
    }

    fn join_with(&mut self, after: Point, is_line: bool) {
        let (before, pivot, radius) = (self.unit, self.at, self.radius);
        let along = before.dot(after);
        let is_straight = along >= 0.0 && (1.0 - along).abs() <= NEARLY;
        if is_straight && self.join != Join::Bevel {
            return;
        }
        let is_back = along < 0.0 && (1.0 + along).abs() <= NEARLY;
        // Skia asks no side of a corner that goes straight back.
        let is_unsided = is_back && self.join == Join::Miter;
        let is_clockwise = is_unsided || before.cross(after) > 0.0;
        let (outer, inner, before, after) = match is_clockwise {
            true => (&mut self.outer, &mut self.inner, before, after),
            false => (&mut self.inner, &mut self.outer, -before, -after),
        };
        let end = after * radius;
        match self.join {
            Join::Bevel => outer.line_to(pivot + end),
            Join::Round => {
                let placed = Matrix {
                    e: pivot.x,
                    f: pivot.y,
                    ..Matrix::scale(radius, radius)
                };
                let parts = arc(before, after, is_clockwise);
                if parts.is_empty() {
                    return;
                }
                // Turned so that the circle's first point is where the arc begins.
                let turn = if is_clockwise { 1.0 } else { -1.0 };
                let turned = placed.after(&Matrix {
                    a: before.x,
                    b: before.y,
                    c: -before.y * turn,
                    d: before.x * turn,
                    e: 0.0,
                    f: 0.0,
                });
                for (points, weight) in parts {
                    outer.go(Step::Conic(points.map(|p| turned.map(p)), weight));
                }
            }
            Join::Miter => {
                let corner = match is_back {
                    true => None,
                    false => corner([before, after], along, is_clockwise, radius, self.least),
                };
                match corner {
                    Some(by) if self.is_line => outer.set_last(pivot + by),
                    Some(by) => outer.line_to(pivot + by),
                    None => {}
                }
                if !is_line || corner.is_none() {
                    outer.line_to(pivot + end);
                }
            }
        }
        // Through the pivot, since the radius may be longer than what is joined.
        inner.line_to(pivot);
        inner.line_to(pivot - end);
    }

    /// Goes around the end of the outline to where its other side ends.
    fn cap_with(&mut self, pivot: Point, normal: Point, stop: Point, is_line: bool) {
        let along = turned_on(normal);
        match self.cap {
            Cap::Butt => self.outer.line_to(stop),
            Cap::Round => {
                let far = pivot + along;
                for (control, to) in [(far + normal, far), (far - normal, stop)] {
                    self.outer.go(Step::Conic([control, to], FRAC_1_SQRT_2));
                }
            }
            Cap::Square => {
                let corners = [pivot + normal + along, pivot - normal + along];
                match is_line {
                    true => self.outer.set_last(corners[0]),
                    false => self.outer.line_to(corners[0]),
                }
                self.outer.line_to(corners[1]);
                if !is_line {
                    self.outer.line_to(stop);
                }
            }
        }
    }

    fn finish(&mut self, is_closed: bool, is_line: bool) {
        if let Some((normal, unit)) = self.first.take() {
            if is_closed {
                self.join_with(unit, is_line);
                self.outer.close();
                let inner = std::mem::take(&mut self.inner);
                if let Some(last) = inner.last() {
                    self.outer.move_to(last);
                    self.outer.add_back(&inner);
                    self.outer.close();
                }
            } else {
                let inner = std::mem::take(&mut self.inner);
                if let (Some(last), Some(first)) = (inner.last(), self.outer_first()) {
                    self.cap_with(self.at, self.normal, last, is_line);
                    self.outer.add_back(&inner);
                    self.cap_with(self.from, -normal, first, self.is_line);
                    self.outer.close();
                }
            }
            let cusps = std::mem::take(&mut self.cusps);
            self.outer.add(&cusps);
        }
        self.inner = Path::new();
        self.is_begun = false;
        self.before = self.outer.steps().len();
    }

    fn outer_first(&self) -> Option<Point> {
        match self.outer.steps().get(self.before)? {
            Step::Move(p) => Some(*p),
            _ => None,
        }
    }

    /// Whether the contour has no length so far.
    fn is_empty(&self) -> bool {
        let is_one = |steps: &[Step]| {
            let mut points = steps.iter().flat_map(Step::points);
            let first = points.next();
            points.all(|p| Some(p) == first)
        };
        is_one(self.inner.steps()) && is_one(&self.outer.steps()[self.before..])
    }
}

/// Which way a cubic curve goes where its derivative is none.
fn way_at_stop(p: [Point; 4], t: f32) -> Point {
    let mut of = p;
    let way = if t.abs() <= NEARLY {
        p[2] - p[0]
    } else if (1.0 - t).abs() <= NEARLY {
        p[3] - p[1]
    } else {
        let cut = crate::curve::cut_cubic(p, t);
        let way = cut[3] - cut[2];
        if way != Point::default() {
            return way;
        }
        of = [cut[0], cut[1], cut[2], cut[3]];
        cut[3] - cut[1]
    };
    match way == Point::default() {
        true => of[3] - of[0],
        false => way,
    }
}

/// Where a line through two points crosses a quadratic curve.
fn hits(from: Point, to: Point, curve: [Point; 3]) -> (usize, [f32; 2]) {
    let way = to - from;
    let [c, b, a] = curve.map(|p| way.cross(p - from));
    unit_roots(a + (c - 2.0 * b), 2.0 * (b - c), c)
}

/// Whether the curve goes back at its control point.
fn is_sharp([a, b, c]: [Point; 3]) -> bool {
    let (mut less, mut more) = (b - a, b - c);
    let (one, two) = (less.squared(), more.squared());
    if one > two {
        std::mem::swap(&mut less, &mut more);
    }
    sized(less, one.max(two)).is_some_and(|less| less.dot(more) > 0.0)
}

/// How far a corner is from the pivot of its join; none where it is cut.
fn corner(
    [before, after]: [Point; 2],
    along: f32,
    is_clockwise: bool,
    radius: f32,
    least: f32,
) -> Option<Point> {
    if along == 0.0 && least <= FRAC_1_SQRT_2 {
        return Some((before + after) * radius);
    }
    let sine = ((1.0 + along) / 2.0).sqrt();
    if sine < least {
        return None;
    }
    let way = if along < 0.0 {
        let way = Point::new(after.y - before.y, before.x - after.x);
        if is_clockwise { way } else { -way }
    } else {
        before + after
    };
    Some(sized(way, radius / sine).unwrap_or_default())
}

/// The unit circle by eighths: the ends of its quarters, and between them their control points.
const ROUND: [Point; 8] = [
    Point::new(1.0, 0.0),
    Point::new(1.0, 1.0),
    Point::new(0.0, 1.0),
    Point::new(-1.0, 1.0),
    Point::new(-1.0, 0.0),
    Point::new(-1.0, -1.0),
    Point::new(0.0, -1.0),
    Point::new(1.0, -1.0),
];

/// The control point, the end and the weight of each conic along the unit circle from (1, 0), by the angle between two of its points, as
/// SkConic::BuildUnitArc has them.
fn arc(from: Point, to: Point, is_clockwise: bool) -> Vec<([Point; 2], f32)> {
    let mut parts = Vec::new();
    let (x, y) = (from.dot(to), from.cross(to));
    if y.abs() <= NEARLY && x > 0.0 && (y == 0.0 || (y > 0.0) == is_clockwise) {
        return parts;
    }
    let y = if is_clockwise { y } else { -y };
    let quarters = if y == 0.0 {
        2
    } else if x == 0.0 {
        if y > 0.0 { 1 } else { 3 }
    } else {
        2 * usize::from(y < 0.0) + usize::from((x < 0.0) != (y < 0.0))
    };
    for at in 0..quarters {
        let points = [ROUND[at * 2 + 1], ROUND[(at * 2 + 2) % 8]];
        parts.push((points, FRAC_1_SQRT_2));
    }
    let (last, end) = (ROUND[quarters * 2], Point::new(x, y));
    let cosine = last.dot(end);
    if cosine < 1.0 {
        let weight = ((1.0 + cosine) / 2.0).sqrt();
        let control = sized(last + end, 1.0 / weight).unwrap_or_default();
        let v = control - last;
        if v.x.abs() > NEARLY || v.y.abs() > NEARLY {
            parts.push(([control, end], weight));
        }
    }
    parts
}

/// Whether a later step of the contour has a length.
fn goes_on(steps: &[Step], at: Point) -> bool {
    steps
        .iter()
        .take_while(|step| !matches!(step, Step::Move(_) | Step::Close))
        .any(|step| step.points().iter().any(|p| *p != at))
}

impl Path {
    /// This path with its line, as SkPaint::kStrokeAndFill_Style has it, to be filled by how often it winds.
    pub fn thickened(&self, pen: &Pen, scale: f32) -> Path {
        if self.drawn().last() == Some(&Step::Close)
            && let Some(rect) = self.behind_points().as_rect()
        {
            let by = pen.width / 2.0;
            return Path::rect(Rect::new(
                rect.left - by,
                rect.top - by,
                rect.right + by,
                rect.bottom + by,
            ));
        }
        let mut all = self.stroked(pen, scale);
        match self.goes_back() {
            true => all.add(&self.turned_back()),
            false => all.add(self),
        }
        all
    }

    /// SkPathPriv::ComputeFirstDirection: whether the contour that reaches furthest down goes against the clock. Of one that crosses itself it
    /// is the greater part that counts, where Skia goes by the corner there.
    fn goes_back(&self) -> bool {
        let mut found = (f32::NEG_INFINITY, 0.0);
        let contours = self.steps().split_inclusive(|step| *step == Step::Close);
        for contour in contours {
            let points: Vec<Point> = contour.iter().flat_map(Step::points).copied().collect();
            let low = points.iter().map(|p| p.y).fold(f32::NEG_INFINITY, f32::max);
            let next = points.iter().cycle().skip(1);
            let area: f32 = points.iter().zip(next).map(|(a, b)| a.cross(*b)).sum();
            if low > found.0 {
                found = (low, area);
            }
        }
        found.1 < 0.0
    }

    /// Each contour the other way around.
    fn turned_back(&self) -> Path {
        let mut all = Path::new();
        for contour in self.steps().split_inclusive(|step| *step == Step::Close) {
            let is_closed = contour.last() == Some(&Step::Close);
            let steps = &contour[..contour.len() - usize::from(is_closed)];
            let ends: Vec<Point> = steps
                .iter()
                .filter_map(|step| step.points().last().copied())
                .collect();
            let Some(last) = ends.last() else {
                continue;
            };
            all.move_to(*last);
            for (at, step) in steps.iter().enumerate().skip(1).rev() {
                all.go(back(step, ends[at - 1]));
            }
            if is_closed {
                all.close();
            }
        }
        all
    }

    /// The outline of this path's line, to be filled by how often it winds; `scale` says how many pixels a unit is.
    pub fn stroked(&self, pen: &Pen, scale: f32) -> Path {
        if pen.width.is_nan() || pen.width <= 0.0 {
            return Path::new();
        }
        if self.drawn().last() == Some(&Step::Close)
            && let Some(rect) = self.behind_points().as_rect()
        {
            return rect_stroked(rect, pen);
        }
        let mut stroker = Stroker::new(pen, scale);
        // Whether the last segment was a line.
        let mut is_line = false;
        let (mut begin, mut at) = (Point::default(), Point::default());
        let steps = self.steps();
        for (index, step) in steps.iter().enumerate() {
            let rest = &steps[index + 1..];
            match *step {
                Step::Move(p) => {
                    stroker.move_to(p);
                    begin = p;
                }
                Step::Line(p) => {
                    stroker.line_to(p, || goes_on(rest, p));
                    is_line = true;
                }
                // Where a line was too short to be drawn a curve begins before it.
                Step::Quadratic([b, c]) => {
                    stroker.curve_to(Curve::Quadratic([stroker.at, b, c]));
                    is_line = false;
                }
                Step::Conic([b, c], weight) => {
                    stroker.curve_to(Curve::Conic([stroker.at, b, c], weight));
                    is_line = false;
                }
                Step::Cubic([b, c, d]) => {
                    stroker.curve_to(Curve::Cubic([stroker.at, b, c, d]));
                    is_line = false;
                }
                Step::Close => {
                    if at != begin {
                        stroker.line_to(begin, || false);
                        is_line = true;
                    }
                    let has_caps = pen.cap != Cap::Butt;
                    if has_caps && stroker.first.is_none() && stroker.is_begun {
                        stroker.line_to(begin, || false);
                        is_line = true;
                    } else if has_caps && stroker.is_empty() {
                        is_line = true;
                    } else {
                        stroker.finish(true, is_line);
                    }
                }
            }
            at = step.points().last().copied().unwrap_or(begin);
        }
        stroker.finish(false, is_line);
        stroker.outer
    }

    /// Goes on with a contour the other way around, from whose end this one has come.
    fn add_back(&mut self, contour: &Path) {
        for pair in contour.steps().windows(2).rev() {
            let to = *pair[0].points().last().expect("a contour is not closed");
            self.go(back(&pair[1], to));
        }
    }
}

/// A step the other way around, to where it came from.
fn back(step: &Step, to: Point) -> Step {
    match *step {
        Step::Line(_) => Step::Line(to),
        Step::Quadratic([control, _]) => Step::Quadratic([control, to]),
        Step::Conic([control, _], weight) => Step::Conic([control, to], weight),
        Step::Cubic([one, two, _]) => Step::Cubic([two, one, to]),
        Step::Move(_) | Step::Close => unreachable!("it is one within a contour"),
    }
}

fn rect_stroked(rect: Rect, pen: &Pen) -> Path {
    let by = pen.width / 2.0;
    let around = Rect::new(
        rect.left - by,
        rect.top - by,
        rect.right + by,
        rect.bottom + by,
    );
    let mut path = Path::new();
    match pen.join {
        Join::Miter if pen.limit >= SQRT_2 => path.add_rect(around),
        Join::Round => path.add_rounded(around, [[by; 2]; 4]),
        Join::Miter | Join::Bevel => {
            let corners = [
                (rect.left, around.top),
                (rect.right, around.top),
                (around.right, rect.top),
                (around.right, rect.bottom),
                (rect.right, around.bottom),
                (rect.left, around.bottom),
                (around.left, rect.bottom),
                (around.left, rect.top),
            ];
            path.move_to(Point::new(corners[0].0, corners[0].1));
            for (x, y) in &corners[1..] {
                path.line_to(Point::new(*x, *y));
            }
            path.close();
        }
    }
    if pen.width < (rect.right - rect.left).min(rect.bottom - rect.top) {
        path.move_to(Point::new(rect.left + by, rect.top + by));
        for (x, y) in [
            (rect.left + by, rect.bottom - by),
            (rect.right - by, rect.bottom - by),
            (rect.right - by, rect.top + by),
        ] {
            path.line_to(Point::new(x, y));
        }
        path.close();
    }
    path
}
