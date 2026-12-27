//! Where a curve is, which way it goes there and where it bends the most: Skia's `SkGeometry.cpp`, whose sums are rounded in this order.

use crate::curve::unit_roots;
use crate::matrix::NEARLY;
use crate::path::Point;
use std::f32::consts::PI;

/// A curve from its first point to its last.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Curve {
    Quadratic([Point; 3]),
    Conic([Point; 3], f32),
    Cubic([Point; 4]),
}

/// (at + b)t + c, along both axes.
fn quadratic(t: f32, of: [Point; 3]) -> Point {
    let [a, b, c] = of;
    Point::new((a.x * t + b.x) * t + c.x, (a.y * t + b.y) * t + c.y)
}

pub fn on_quadratic(p: [Point; 3], t: f32) -> Point {
    let [a, b, c] = p;
    let second = a.to(b) * 2.0;
    quadratic(t, [c - b * 2.0 + a, second, a])
}

fn cubic_way(p: [Point; 4], t: f32) -> Point {
    let [a, b, c, d] = p;
    quadratic(t, [d + (b - c) * 3.0 - a, (c - b * 2.0 + a) * 2.0, b - a])
}

fn on_cubic(p: [Point; 4], t: f32) -> Point {
    let [a, b, c, d] = p;
    let third = d + (b - c) * 3.0 - a;
    let first = quadratic(t, [third, (c - b * 2.0 + a) * 3.0, (b - a) * 3.0]);
    first * t + a
}

impl Curve {
    pub fn at(&self, t: f32) -> Point {
        match *self {
            Curve::Quadratic(p) => on_quadratic(p, t),
            Curve::Conic([a, b, c], weight) => {
                let weighed = b * weight;
                let over = quadratic(t, [c - weighed * 2.0 + a, (weighed - a) * 2.0, a]);
                let slope = (weight - 1.0) * 2.0;
                let under = ((0.0 - slope) * t + slope) * t + 1.0;
                Point::new(over.x / under, over.y / under)
            }
            Curve::Cubic(p) => on_cubic(p, t),
        }
    }

    /// Along the curve; at an end beside which its control point stands, towards the next point that is another.
    pub fn way(&self, t: f32) -> Point {
        match *self {
            Curve::Quadratic([a, b, c]) | Curve::Conic([a, b, c], _)
                if t == 0.0 && a == b || t == 1.0 && b == c =>
            {
                c - a
            }
            Curve::Quadratic([a, b, c]) => {
                let first = b - a;
                let way = (c - b - first) * t + first;
                way + way
            }
            Curve::Conic([a, b, c], weight) => {
                let (all, first) = (c - a, (b - a) * weight);
                quadratic(t, [all * weight - all, all - first - first, first])
            }
            Curve::Cubic([a, b, c, d]) if t == 0.0 && a == b || t == 1.0 && c == d => {
                let way = if t == 0.0 { c - a } else { d - b };
                match way == Point::default() {
                    true => d - a,
                    false => way,
                }
            }
            Curve::Cubic(p) => cubic_way(p, t),
        }
    }
}

pub fn bends_most_quadratic([a, b, c]: [Point; 3]) -> f32 {
    let (first, second) = (b - a, a - b - b + c);
    let (over, under) = (-first.dot(second), second.dot(second));
    if over <= 0.0 {
        0.0
    } else if over >= under {
        1.0
    } else {
        over / under
    }
}

/// Where a cubic curve is straight on its way from one side to the other.
pub fn inflections([a, b, c, d]: [Point; 4]) -> (usize, [f32; 2]) {
    let (first, second) = (b - a, c - b * 2.0 + a);
    let third = d + (b - c) * 3.0 - a;
    unit_roots(second.cross(third), first.cross(third), first.cross(second))
}

/// The roots of a polynomial of degree three, kept from 0 to 1, each once and the least first.
fn unit_roots_of_cubic(of: [f32; 4]) -> Vec<f32> {
    if of[0].abs() <= NEARLY {
        let (count, roots) = unit_roots(of[1], of[2], of[3]);
        return roots[..count].to_vec();
    }
    let by = 1.0 / of[0];
    let [a, b, c] = [of[1] * by, of[2] * by, of[3] * by];
    let q = (a * a - b * 3.0) / 9.0;
    let r = (2.0 * a * a * a - 9.0 * a * b + 27.0 * c) / 54.0;
    let cube = q * q * q;
    let under = r * r - cube;
    let third = a / 3.0;
    if under < 0.0 {
        let cosine = (r / cube.sqrt()).clamp(-1.0, 1.0);
        let angle = math::acos(f64::from(cosine)) as f32;
        let size = -2.0 * q.sqrt();
        let mut roots = [angle, angle + 2.0 * PI, angle - 2.0 * PI]
            .map(|v| size * math::cos(f64::from(v / 3.0)) as f32 - third)
            .map(|v| v.clamp(0.0, 1.0))
            .to_vec();
        roots.sort_by(f32::total_cmp);
        roots.dedup();
        return roots;
    }
    let size = f64::from(r.abs() + under.sqrt());
    let mut v = math::pow(size, f64::from(0.333_333_3_f32)) as f32;
    if r > 0.0 {
        v = -v;
    }
    if v != 0.0 {
        v += q / v;
    }
    vec![(v - third).clamp(0.0, 1.0)]
}

/// Where a cubic curve may bend the most.
pub fn bends_most_cubic(p: [Point; 4]) -> Vec<f32> {
    let of = |axis: fn(&Point) -> f32| {
        let [a, b, c, d] = p.map(|p| axis(&p));
        let (first, second) = (b - a, c - 2.0 * b + a);
        let third = d + 3.0 * (b - c) - a;
        [
            third * third,
            3.0 * second * third,
            2.0 * second * second + third * first,
            first * second,
        ]
    };
    let (x, y) = (of(|p| p.x), of(|p| p.y));
    unit_roots_of_cubic(std::array::from_fn(|at| x[at] + y[at]))
}

/// Where a cubic curve stops and goes back.
pub fn cusp(p: [Point; 4]) -> Option<f32> {
    if p[0] == p[1] || p[2] == p[3] {
        return None;
    }
    let is_on_one_side = |tested: usize, line: usize| {
        let way = p[line + 1] - p[line];
        way.cross(p[tested] - p[line]) * way.cross(p[tested + 1] - p[line]) >= 0.0
    };
    if is_on_one_side(0, 2) || is_on_one_side(2, 0) {
        return None;
    }
    let sizes = [0, 1, 2].map(|at| (p[at + 1] - p[at]).squared());
    let nearly = (sizes[0] + sizes[1] + sizes[2]) * 1e-8;
    let most = bends_most_cubic(p).into_iter();
    most.filter(|t| 0.0 < *t && *t < 1.0)
        .find(|t| cubic_way(p, *t).squared() < nearly)
}
