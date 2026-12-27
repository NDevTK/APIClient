//! Lines as thin as a pixel: Skia's `SkScan_Antihair.cpp` and `SkScan_Hairline.cpp`. Each goes over two pixels, by how far it is from the
//! middle of both, so a path that crosses itself is drawn twice where it does.

use crate::bend;
use crate::curve::{cut_cubic, cut_cubic_twice, quadratics_of_conic};
use crate::cut::{x_at, y_at};
use crate::matrix::Matrix;
use crate::path::{Area, Path, Point, Rect, Step};
use crate::rows::Sink;
use crate::stroke::{Cap, Pen};

/// How much of a pixel such a line covers in place of the pen's; none where that is wider than a pixel.
pub fn cover(pen: &Pen, matrix: &Matrix) -> Option<f32> {
    // SkDraw.cpp's fast_len, which is no length.
    let long = |x: f32, y: f32| {
        let (x, y) = ((x * pen.width).abs(), (y * pen.width).abs());
        x.max(y) + x.min(y) / 2.0
    };
    let (across, down) = (long(matrix.a, matrix.b), long(matrix.c, matrix.d));
    (across <= 1.0 && down <= 1.0).then_some((across + down) * 0.5)
}

const HALF: i32 = 1 << 15;
/// Both ends of a line are cut to this, for which its numbers have the bits.
const FAR: f32 = 32767.0;

struct Hair<'s> {
    area: Area,
    /// Whether some of a line may be outside of the area, so that each pixel is asked.
    is_cut: bool,
    sink: &'s mut dyn Sink,
}

/// A line along one of the axes or nearer to it than to the other, by its places along both, in 64ths.
struct Line {
    from: i32,
    to: i32,
    /// Of its middle in the first pixel, in 65536ths, and by how much that changes with each pixel.
    start: i32,
    slope: i32,
    is_level: bool,
}

fn part(cover: i32, of: i32) -> u8 {
    ((cover * of) >> 6) as u8
}

fn finer(v: f32) -> i32 {
    (v * 64.0) as i32
}

impl Hair<'_> {
    /// Two pixels beside each other across the line, whose first is before `across`.
    fn pixels(&mut self, line: &Line, along: i32, across: i32, count: i32, of: i32) {
        let across = across.wrapping_add(HALF);
        let place = across >> 16;
        let second = (across >> 8) & 255;
        let is_straight = line.slope == 0;
        for (place, cover) in [(place - 1, 255 - second), (place, second)] {
            let cover = if of == 64 {
                cover as u8
            } else {
                part(cover, of)
            };
            let (x, y) = if line.is_level {
                (along, place)
            } else {
                (place, along)
            };
            if is_straight {
                let (width, height) = if line.is_level {
                    (count, 1)
                } else {
                    (1, count)
                };
                let area = Area {
                    left: x,
                    top: y,
                    right: x + width,
                    bottom: y + height,
                };
                let area = area.meet(self.area);
                if cover > 0 && !area.is_empty() {
                    self.sink.block(area, cover);
                }
            } else if !self.is_cut {
                self.sink.one(x, y, cover);
            } else if self.area.left <= x
                && x < self.area.right
                && self.area.top <= y
                && y < self.area.bottom
            {
                self.sink.row(x, y, &[cover]);
            }
        }
    }

    fn drawn(&mut self, line: &Line) {
        let (mut from, mut to) = (line.from >> 6, (line.to + 63) >> 6);
        let (mut first, mut last) = match to - from == 1 {
            true => (line.to - line.from, 0),
            false => (64 - (line.from & 63), line.to & 63),
        };
        let mut across = line.start;
        let (low, high) = match line.is_level {
            true => (self.area.left, self.area.right),
            false => (self.area.top, self.area.bottom),
        };
        if from >= high || to <= low {
            return;
        }
        if from < low {
            across += line.slope * (low - from);
            (from, first) = (low, 64);
            if to - from == 1 {
                (first, last) = (((line.to - 1) & 63) + 1, 0);
            }
        }
        if to > high {
            (to, last) = (high, 0);
        }
        if from == to {
            return;
        }
        let end = across + (to - from - 1) * line.slope;
        let least = ((across.min(end) - HALF) >> 16) - 1;
        let most = ((across.max(end) + HALF + 65535) >> 16) + 1;
        let (low, high) = match line.is_level {
            true => (self.area.top, self.area.bottom),
            false => (self.area.left, self.area.right),
        };
        if least >= high || most <= low {
            return;
        }
        self.pixels(line, from, across, 1, first);
        across += line.slope;
        from += 1;
        let whole = to - from - i32::from(last > 0);
        if whole > 0 && line.slope == 0 {
            self.pixels(line, from, across, whole, 64);
        } else {
            for along in from..from + whole.max(0) {
                self.pixels(line, along, across, 1, 64);
                across += line.slope;
            }
        }
        if last > 0 {
            self.pixels(line, to - 1, across, 1, last);
        }
    }

    /// Between two points in 64ths, each of which is within the numbers that a line has.
    fn part(&mut self, whole: [i32; 4]) {
        const MOST: i32 = 511 * 64;
        // Those that are left, the next one last.
        let mut left = vec![whole];
        while let Some([x0, y0, x1, y1]) = left.pop() {
            if (x1 - x0).abs() > MOST || (y1 - y0).abs() > MOST {
                let (x, y) = ((x0 >> 1) + (x1 >> 1), (y0 >> 1) + (y1 >> 1));
                left.extend([[x, y, x1, y1], [x0, y0, x, y]]);
            } else {
                self.short([x0, y0, x1, y1]);
            }
        }
    }

    fn short(&mut self, [x0, y0, x1, y1]: [i32; 4]) {
        let is_level = (x1 - x0).abs() > (y1 - y0).abs();
        let [mut a, mut b] = match is_level {
            true => [(x0, y0), (x1, y1)],
            false => [(y0, x0), (y1, x1)],
        };
        if a.0 > b.0 {
            std::mem::swap(&mut a, &mut b);
        }
        if a == b {
            return;
        }
        let slope = ((b.1 - a.1) << 16) / (b.0 - a.0);
        let to_center = 32 - (a.0 & 63);
        let start = match slope == 0 && a.1 == b.1 {
            true => a.1 << 10,
            false => (a.1 << 10) + ((slope * to_center + 32) >> 6),
        };
        self.drawn(&Line {
            from: a.0,
            to: b.0,
            start,
            slope,
            is_level,
        });
    }

    fn lines(&mut self, points: &[Point]) {
        for pair in points.windows(2) {
            let area = Rect::from(self.area);
            let around = Rect::new(
                area.left - 1.0,
                area.top - 1.0,
                area.right + 1.0,
                area.bottom + 1.0,
            );
            let all = Rect::new(-FAR, -FAR, FAR, FAR);
            let cut = line_in([pair[0], pair[1]], all).and_then(|line| line_in(line, around));
            if let Some([a, b]) = cut {
                let [x0, y0, x1, y1] = [a.x, a.y, b.x, b.y].map(finer);
                self.is_cut = (x0.min(x1) >> 6) - 1 < self.area.left
                    || (y0.min(y1) >> 6) - 1 < self.area.top
                    || ((x0.max(x1) + 63) >> 6) + 1 > self.area.right
                    || ((y0.max(y1) + 63) >> 6) + 1 > self.area.bottom;
                self.part([x0, y0, x1, y1]);
            }
        }
    }

    fn quadratic(&mut self, p: [Point; 3]) {
        let [a, b, c] = p;
        let off = |a: f32, b: f32, c: f32| ((a + c) / 2.0 - b).abs().ceil() as u32;
        let (x, y) = (off(a.x, b.x, c.x), off(a.y, b.y, c.y));
        let off = x.max(y).saturating_add(x.min(y) >> 1);
        let level = ((33 - off.leading_zeros()) >> 1).min(5);
        self.along(1 << level, p[0], p[2], |t| bend::on_quadratic(p, t));
    }

    /// Lines between so many places on a curve.
    fn along(&mut self, count: usize, from: Point, to: Point, at: impl Fn(f32) -> Point) {
        let by = 1.0 / count as f32;
        let mut t = 0.0;
        let mut points = vec![from];
        for _ in 1..count {
            t += by;
            points.push(at(t));
        }
        points.push(to);
        if points.iter().all(|p| p.is_finite()) {
            self.lines(&points);
        }
    }

    fn cubic(&mut self, p: [Point; 4]) {
        let goes_on =
            |at: usize, pivot: usize, to: usize| (p[at] - p[pivot]).dot(p[to] - p[pivot]) >= 0.0;
        if goes_on(1, 0, 3) && goes_on(2, 0, 3) && goes_on(1, 3, 0) && goes_on(2, 3, 0) {
            return self.even_cubic(p);
        }
        let turns = bend::bends_most_cubic(p).into_iter();
        let turns: Vec<f32> = turns.filter(|t| 0.0 < *t && *t < 1.0).collect();
        for part in parts(p, &turns) {
            self.even_cubic(part);
        }
    }

    fn even_cubic(&mut self, p: [Point; 4]) {
        let [a, b, c, d] = p;
        let (third, thirds) = (1.0 / 3.0, 2.0 / 3.0);
        let (one, two) = (b - (d * third + a * thirds), c - (a * third + d * thirds));
        let off = one
            .x
            .abs()
            .max(two.x.abs())
            .max(one.y.abs().max(two.y.abs()));
        let (mut near, mut count) = (0.125, 1);
        while count < 512 && (off >= near || off.is_nan()) {
            near *= 4.0;
            count *= 2;
        }
        let curve = bend::Curve::Cubic(p);
        self.along(count, a, d, |t| curve.at(t));
    }
}

/// A cubic curve cut at places in their order.
fn parts(mut p: [Point; 4], at: &[f32]) -> Vec<[Point; 4]> {
    let mut all = Vec::new();
    let mut last = 0.0;
    for pair in at.chunks(2) {
        let within = |t: f32| ((t - last) / (1.0 - last)).clamp(0.0, 1.0);
        match pair {
            [one, two] => {
                let (one, two) = (within(*one), within(*two));
                let [first, second, third] = cut_cubic_twice(p, one, two);
                all.extend([first, second]);
                (p, last) = (third, pair[1]);
            }
            _ => {
                let [a, b, c, d, e, f, g] = cut_cubic(p, within(pair[0]));
                all.push([a, b, c, d]);
                p = [d, e, f, g];
            }
        }
    }
    all.push(p);
    all
}

/// What of a line is in a rectangle, as SkLineClipper::IntersectLine has it.
fn line_in(line: [Point; 2], within: Rect) -> Option<[Point; 2]> {
    let [a, b] = line;
    let around = Rect::of(a, b);
    let is_in = around.left >= within.left
        && around.right <= within.right
        && around.top >= within.top
        && around.bottom <= within.bottom;
    if is_in {
        return Some(line);
    }
    let is_beside = around.right < within.left
        || around.left > within.right
        || around.bottom < within.top
        || around.top > within.bottom;
    if is_beside || !a.is_finite() || !b.is_finite() {
        return None;
    }
    let mut cut = line;
    let (top, bottom) = if a.y < b.y { (0, 1) } else { (1, 0) };
    if cut[top].y < within.top {
        cut[top] = Point::new(x_at(line, within.top), within.top);
    }
    if cut[bottom].y > within.bottom {
        cut[bottom] = Point::new(x_at(line, within.bottom), within.bottom);
    }
    let (left, right) = if cut[0].x < cut[1].x { (0, 1) } else { (1, 0) };
    let is_upright = cut[0].x == cut[1].x && within.left <= cut[0].x && cut[0].x <= within.right;
    if (cut[right].x <= within.left || cut[left].x >= within.right) && !is_upright {
        return None;
    }
    if cut[left].x < within.left {
        cut[left] = Point::new(within.left, y_at(cut, within.left));
    }
    if cut[right].x > within.right {
        cut[right] = Point::new(within.right, y_at(cut, within.right));
    }
    Some(cut)
}

/// Has the ends of a piece go on by what a cap covers.
fn extended(points: &mut [Point], cap: Cap, is_first: bool, is_last: bool) {
    let by = match cap {
        Cap::Butt => return,
        Cap::Round => std::f32::consts::PI / 8.0,
        Cap::Square => 0.5,
    };
    let count = points.len();
    let mut go = |place: &dyn Fn(usize) -> usize, else_to: f32| {
        let first = points[place(0)];
        let other = (1..count).find(|at| points[place(*at)] != first);
        let way = other.map_or(Point::new(else_to, 0.0), |at| {
            let v = first - points[place(at)];
            let (x, y) = (f64::from(v.x), f64::from(v.y));
            let by = 1.0 / (x * x + y * y).sqrt();
            Point::new((x * by) as f32, (y * by) as f32)
        });
        // Those that stand where the end is go with it, but for one.
        for at in 0..other.unwrap_or(count - 1) {
            points[place(at)] = points[place(at)] + way * by;
        }
    };
    if is_first {
        go(&|at| at, 1.0);
    }
    if is_last {
        go(&|at| count - 1 - at, -1.0);
    }
}

/// Draws a path whose points are on the screen.
pub fn draw(path: &Path, cap: Cap, area: Area, sink: &mut dyn Sink) {
    let mut hair = Hair {
        area,
        is_cut: false,
        sink,
    };
    let steps = path.steps();
    // Where its caps have the contour begin and end, between which it is closed, and where its next step begins.
    let (mut first, mut last) = (Point::default(), Point::default());
    let mut at = Point::default();
    let mut is_closed = false;
    for (index, step) in steps.iter().enumerate() {
        let is_first = index > 0 && matches!(steps[index - 1], Step::Move(_));
        let next = steps.get(index + 1);
        let is_last = matches!(next, None | Some(Step::Move(_) | Step::Close));
        if let Step::Move(p) = step {
            (first, last, at) = (*p, *p, *p);
            let mut rest = steps[index + 1..].iter();
            let end = rest.find(|step| matches!(step, Step::Move(_) | Step::Close));
            is_closed = end == Some(&Step::Close);
            continue;
        }
        let mut points = match step {
            Step::Close => vec![last, first],
            step => [&[at], step.points()].concat(),
        };
        at = *points.last().expect("its first point at least");
        let is_point = points.iter().all(|p| *p == points[0]);
        match step {
            // One of a contour without a length has caps.
            Step::Close if !is_first => {}
            _ if is_closed && !is_point && *step != Step::Close => {}
            _ => extended(&mut points, cap, is_first, is_last),
        }
        match (step, &points[..]) {
            (Step::Quadratic(_), &[a, b, c]) => hair.quadratic([a, b, c]),
            (Step::Conic(_, weight), &[a, b, c]) => {
                quadratics_of_conic([a, b, c], *weight, |p| hair.quadratic(p));
            }
            (Step::Cubic(_), &[a, b, c, d]) => hair.cubic([a, b, c, d]),
            _ => hair.lines(&points),
        }
        if is_first && *step != Step::Close {
            first = points[0];
        }
        last = *points.last().expect("its first point at least");
    }
}
