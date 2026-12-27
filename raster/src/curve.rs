//! Curves cut where they turn in y, and conics as quadratic ones: Skia's `SkGeometry.cpp`, to the bit, since each point is rounded
//! again for the edges.

use crate::path::Point;

/// Where 0 < t < 1 is the quotient.
fn unit_quotient(mut a: f32, mut b: f32) -> Option<f32> {
    if a < 0.0 {
        (a, b) = (-a, -b);
    }
    if b == 0.0 || a == 0.0 || a >= b {
        return None;
    }
    let t = a / b;
    (t > 0.0).then_some(t)
}

/// The roots of at² + bt + c between 0 and 1, the lesser first.
pub fn unit_roots(a: f32, b: f32, c: f32) -> (usize, [f32; 2]) {
    let mut roots = [0.0; 2];
    let mut count = 0;
    let mut add = |t: Option<f32>| {
        if let Some(t) = t {
            roots[count] = t;
            count += 1;
        }
    };
    if a == 0.0 {
        add(unit_quotient(-c, b));
        return (count, roots);
    }
    let under = f64::from(b) * f64::from(b) - 4.0 * f64::from(a) * f64::from(c);
    if under < 0.0 {
        return (0, roots);
    }
    let root = under.sqrt() as f32;
    if !root.is_finite() {
        return (0, roots);
    }
    let q = if b < 0.0 {
        -(b - root) / 2.0
    } else {
        -(b + root) / 2.0
    };
    add(unit_quotient(q, a));
    add(unit_quotient(c, q));
    if count == 2 {
        if roots[0] > roots[1] {
            roots.swap(0, 1);
        } else if roots[0] == roots[1] {
            count = 1;
        }
    }
    (count, roots)
}

/// v0 + (v1 - v0) * t, in that order of rounding.
fn between(a: Point, b: Point, t: f32) -> Point {
    Point {
        x: a.x + (b.x - a.x) * t,
        y: a.y + (b.y - a.y) * t,
    }
}

/// A quadratic curve cut in two.
pub fn halves_of_quadratic(p: [Point; 3], t: f32) -> [Point; 5] {
    let (one, two) = (between(p[0], p[1], t), between(p[1], p[2], t));
    [p[0], one, between(one, two, t), two, p[2]]
}

/// Gives the parts of a quadratic curve between which it turns in y.
pub fn turns_of_quadratic(p: [Point; 3], mut give: impl FnMut([Point; 3])) {
    let [a, mut b, c] = p.map(|p| p.y);
    let (first, second) = (a - b, b - c);
    let turns = first == 0.0
        || if first < 0.0 {
            -second < 0.0
        } else {
            second < 0.0
        };
    if turns {
        if let Some(t) = unit_quotient(a - b, a - b - b + c) {
            let [_, mut one, middle, mut two, _] = halves_of_quadratic(p, t);
            (one.y, two.y) = (middle.y, middle.y);
            give([p[0], one, middle]);
            give([middle, two, p[2]]);
            return;
        }
        // No place was found for a turn that is too small: the control point goes to the end that is nearer.
        b = if (a - b).abs() < (b - c).abs() { a } else { c };
    }
    give([p[0], Point { x: p[1].x, y: b }, p[2]]);
}

/// A cubic curve cut in two.
pub fn cut_cubic(p: [Point; 4], t: f32) -> [Point; 7] {
    let [ab, bc, cd] = [0, 1, 2].map(|i| between(p[i], p[i + 1], t));
    let (abc, bcd) = (between(ab, bc, t), between(bc, cd, t));
    [p[0], ab, abc, between(abc, bcd, t), bcd, cd, p[3]]
}

/// A cubic curve cut in three.
pub fn cut_cubic_twice(p: [Point; 4], t: f32, next: f32) -> [[Point; 4]; 3] {
    let (one, two) = (cut_cubic(p, t), cut_cubic(p, next));
    // Between the two cuts: each second-order point of one cut goes on by the other's t.
    let first = between(one[2], one[4], next);
    let second = between(two[2], two[4], t);
    let (from, to) = (one[3], two[3]);
    [
        [p[0], one[1], one[2], from],
        [from, first, second, to],
        [to, two[4], two[5], p[3]],
    ]
}

/// The same as `cut_cubic` with every point rounded once.
pub fn halves_of_cubic(p: [Point; 4], t: f64) -> [Point; 7] {
    let of = |axis: fn(&Point) -> f32| {
        let between = |a: f64, b: f64| a + (b - a) * t;
        let [a, b, c, d] = p.map(|p| f64::from(axis(&p)));
        let [ab, bc, cd] = [between(a, b), between(b, c), between(c, d)];
        let (abc, bcd) = (between(ab, bc), between(bc, cd));
        [a, ab, abc, between(abc, bcd), bcd, cd, d].map(|v| v as f32)
    };
    let (x, y) = (of(|p| p.x), of(|p| p.y));
    std::array::from_fn(|i| Point::new(x[i], y[i]))
}

/// Gives the parts of a cubic curve between which it turns in y.
pub fn turns_of_cubic(p: [Point; 4], mut give: impl FnMut([Point; 4])) {
    let [a, b, c, d] = p.map(|p| p.y);
    let (count, roots) = unit_roots(d - a + 3.0 * (b - c), 2.0 * (a - b - b + c), b - a);
    match count {
        0 => give(p),
        1 => {
            let mut q = cut_cubic(p, roots[0]);
            (q[2].y, q[4].y) = (q[3].y, q[3].y);
            give([q[0], q[1], q[2], q[3]]);
            give([q[3], q[4], q[5], q[6]]);
        }
        _ => {
            let [mut one, mut two, mut three] = cut_cubic_twice(p, roots[0], roots[1]);
            (one[2].y, two[1].y) = (one[3].y, one[3].y);
            (two[2].y, three[1].y) = (two[3].y, two[3].y);
            [one, two, three].into_iter().for_each(give);
        }
    }
}

/// A conic: a quadratic curve whose control point has a weight.
#[derive(Clone, Copy)]
struct Conic {
    points: [Point; 3],
    weight: f32,
}

/// How far a quadratic curve in the place of a conic may be off it, in pixels.
const TOLERANCE: f32 = 0.25;
/// A conic becomes at most 2 to this of them.
const MOST_CUTS: usize = 5;

fn is_between(a: f32, b: f32, c: f32) -> bool {
    (a - b) * (c - b) <= 0.0
}

impl Conic {
    /// How often it is cut in halves until each is as good as a quadratic curve.
    fn cuts(&self) -> usize {
        let [a, b, c] = self.points;
        let less = self.weight - 1.0;
        let k = less / (4.0 * (2.0 + less));
        let (x, y) = (k * (a.x - 2.0 * b.x + c.x), k * (a.y - 2.0 * b.y + c.y));
        let mut error = (x * x + y * y).sqrt();
        let mut cuts = 0;
        while cuts < MOST_CUTS && error > TOLERANCE {
            error *= 0.25;
            cuts += 1;
        }
        cuts
    }

    fn halves(&self) -> [Conic; 2] {
        let scale = 1.0 / (1.0 + self.weight);
        let [a, b, c] = self.points;
        // Chrome builds Skia with SK_SUPPORT_LEGACY_CONIC_CHOP, whose sums are rounded in this order.
        let of = |axis: fn(Point) -> f32| {
            let [a, b, c] = [axis(a), self.weight * axis(b), axis(c)];
            [
                (a + b) * scale,
                (a + b * 2.0 + c) * scale * 0.5,
                (b + c) * scale,
            ]
        };
        let (x, y) = (of(|p| p.x), of(|p| p.y));
        let [mut one, mut middle, mut two] = std::array::from_fn(|at| Point::new(x[at], y[at]));
        if is_between(a.y, b.y, c.y) {
            // What did not turn does not turn after the rounding either.
            if !is_between(a.y, middle.y, c.y) {
                let is_nearer = (middle.y - a.y).abs() < (middle.y - c.y).abs();
                middle.y = if is_nearer { a.y } else { c.y };
            }
            if !is_between(a.y, one.y, middle.y) {
                one.y = a.y;
            }
            if !is_between(middle.y, two.y, c.y) {
                two.y = c.y;
            }
        }
        let weight = (0.5 + self.weight * 0.5).sqrt();
        [[a, one, middle], [middle, two, c]].map(|points| Conic { points, weight })
    }
}

/// Gives the quadratic curves that stand for a conic.
pub fn quadratics_of_conic(points: [Point; 3], weight: f32, mut give: impl FnMut([Point; 3])) {
    debug_assert!(weight >= 0.0 && weight.is_finite(), "the weight of a conic");
    let mut parts = vec![Conic { points, weight }];
    for _ in 0..parts[0].cuts() {
        parts = parts.iter().flat_map(Conic::halves).collect();
    }
    for part in parts {
        give(part.points);
    }
}
