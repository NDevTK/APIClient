//! Where a cubic curve has a value, found as Skia's `SkCubics` and `SkQuads` find it: which of several roots is the first, and which
//! are left out, is seen in the picture.

/// Up to three of them, in the order in which they were found.
#[derive(Clone, Copy)]
struct Roots {
    all: [f64; 3],
    count: usize,
}

impl Roots {
    const NONE: Roots = Roots {
        all: [0.0; 3],
        count: 0,
    };

    fn of(root: f64) -> Roots {
        let mut roots = Roots::NONE;
        roots.push(root);
        roots
    }

    fn push(&mut self, root: f64) {
        self.all[self.count] = root;
        self.count += 1;
    }

    fn each(&self) -> &[f64] {
        &self.all[..self.count]
    }

    fn push_new(&mut self, root: f64, is_same: fn(f64, f64) -> bool) {
        if !self.each().iter().any(|other| is_same(*other, root)) {
            self.push(root);
        }
    }
}

fn is_zero(v: f64) -> bool {
    v.abs() < f64::from(f32::EPSILON)
}

/// Whether two doubles are at most 16 of the last bits of the greater apart.
fn is_equal(a: f64, b: f64) -> bool {
    let size = |v: f64| f64::from_bits(v.to_bits() & 0x7FF << 52);
    let most = size(a).max(f64::MIN_POSITIVE).max(size(b));
    a == b || (b - a).abs() < most * (f64::EPSILON * 17.0)
}

fn is_same(a: f64, b: f64) -> bool {
    if is_zero(a) {
        is_zero(b)
    } else {
        is_equal(a, b)
    }
}

/// a x^2 + b x + c.
fn of_quadratic([a, b, c]: [f64; 3]) -> Roots {
    if a == 0.0 || (b / a).abs() >= 1.0e16 {
        let root = -c / b;
        return match is_zero(b) {
            true if is_zero(c) => Roots::of(0.0),
            false if root.is_finite() => Roots::of(root),
            _ => Roots::NONE,
        };
    }
    let b = -0.5 * b;
    let (square, product) = (b * b, a * c);
    let mut discriminant = square - product;
    if 3.0 * discriminant.abs() < square + product {
        discriminant += b.mul_add(b, -square) - a.mul_add(c, -product);
    }
    if !discriminant.is_finite() || discriminant < 0.0 {
        return Roots::NONE;
    }
    let far = b + discriminant
        .sqrt()
        .copysign(if b > 0.0 { 1.0 } else { -1.0 });
    let both = match discriminant == 0.0 {
        true => [b / a, b / a],
        false => [far / a, c / far],
    };
    let mut roots = Roots::NONE;
    for root in both.into_iter().filter(|root| root.is_finite()) {
        roots.push(if is_zero(root) { 0.0 } else { root });
    }
    if roots.count == 2 && is_equal(roots.all[0], roots.all[1]) {
        roots.count = 1;
    }
    roots
}

/// a x^3 + b x^2 + c x + d.
fn of_cubic([a, b, c, d]: [f64; 4]) -> Roots {
    let is_quadratic = match is_zero(b) {
        true => is_zero(a),
        false => (a / b).abs() < 1.0e-7,
    };
    if is_quadratic {
        return of_quadratic([b, c, d]);
    }
    if is_zero(d) {
        let mut roots = of_quadratic([a, b, c]);
        roots.push_new(0.0, |other, _| is_zero(other));
        return roots;
    }
    if is_zero(a + b + c + d) {
        let mut roots = of_quadratic([a, a + b, -d]);
        roots.push_new(1.0, is_equal);
        return roots;
    }
    let by = 1.0 / a;
    let (a, b, c) = (b * by, c * by, d * by);
    let q = (a * a - b * 3.0) / 9.0;
    let r = (2.0 * (a * a) * a - 9.0 * a * b + 27.0 * c) / 54.0;
    let (r_2, q_3) = (r * r, q * q * q);
    let difference = r_2 - q_3;
    if !difference.is_finite() {
        return Roots::NONE;
    }
    let third = a / 3.0;
    if difference < 0.0 {
        let angle = math::acos((r / q_3.sqrt()).clamp(-1.0, 1.0));
        let size = -2.0 * q.sqrt();
        let turn = 2.0 * std::f64::consts::PI;
        let mut roots = Roots::NONE;
        for angle in [angle / 3.0, (angle + turn) / 3.0, (angle - turn) / 3.0] {
            roots.push_new(size * math::cos(angle) - third, is_same);
        }
        return roots;
    }
    let mut v = math::cbrt(r.abs() + difference.sqrt());
    if r > 0.0 {
        v = -v;
    }
    if !is_zero(v) {
        v += q / v;
    }
    let mut roots = Roots::of(v - third);
    if !is_zero(r_2) && is_equal(r_2, q_3) {
        roots.push_new(-v / 2.0 - third, is_same);
    }
    roots
}

/// The roots between 0 and 1, and those that are nearly either.
fn between(all: Roots) -> Roots {
    let mut roots = Roots::NONE;
    for root in all.each() {
        match *root {
            root if root <= 1.00005 && (root >= 1.0 || is_equal(root, 1.0)) => {
                roots.push_new(1.0, is_equal);
            }
            root if root >= -0.00005 && (root <= 0.0 || is_zero(root)) => {
                roots.push_new(0.0, |other, _| is_zero(other));
            }
            root if root > 0.0 && root < 1.0 => roots.push(root),
            _ => {}
        }
    }
    roots
}

fn value([a, b, c, d]: [f64; 4], at: f64) -> f64 {
    at.mul_add(at.mul_add(at.mul_add(a, b), c), d)
}

/// By halving what lies between the places where the curve turns.
fn by_halves(of: [f64; 4]) -> Roots {
    let is_root = |v: f64| v.abs() < 1.0e-8;
    if !of.iter().all(|v| v.is_finite()) {
        return Roots::NONE;
    }
    let turns = of_quadratic([3.0 * of[0], 2.0 * of[1], of[2]]);
    let mut stops = vec![0.0, 1.0];
    stops.extend(turns.each().iter().filter(|t| (0.0..=1.0).contains(*t)));
    stops.sort_by(f64::total_cmp);
    let mut roots = Roots::NONE;
    for stop in stops.windows(2) {
        let (mut from, mut to) = (stop[0], stop[1]);
        let first = value(of, from);
        let mut found = is_root(first).then_some(from);
        if found.is_none() && first * value(of, to) <= 0.0 {
            for _ in 0..1000 {
                let middle = (from + to) / 2.0;
                let v = value(of, middle);
                if is_root(v) {
                    found = Some(middle);
                    break;
                }
                match (v < 0.0) == (first < 0.0) {
                    true => from = middle,
                    false => to = middle,
                }
            }
        }
        if let Some(root) = found {
            roots.push_new(root, |a, b| (a - b).abs() < 1.0e-8);
        }
    }
    roots
}

/// Where the cubic curve with these values at its four points has the value `at`.
pub fn of_curve(points: [f32; 4], at: f32) -> Option<f64> {
    let [a, b, c, d] = points.map(f64::from);
    let of = [
        -a + 3.0 * b - 3.0 * c + d,
        3.0 * a - 6.0 * b + 3.0 * c,
        -3.0 * a + 3.0 * b,
        a - f64::from(at),
    ];
    let right = |roots: Roots| {
        let mut all = roots.each().iter();
        all.find(|root| value(of, **root).abs() < 0.00001).copied()
    };
    right(between(of_cubic(of))).or_else(|| right(by_halves(of)))
}

/// A place next to it where that finds none, by steps that halve.
pub fn near_curve(points: [f32; 4], at: f32) -> f32 {
    let [d, b, c, a] = points;
    let of = [a + 3.0 * (b - c) - d, 3.0 * (c - b - b + d), 3.0 * (b - d)];
    let at = at - d;
    let (mut t, mut step, mut best, mut closest) = (0.5_f32, 0.25_f32, 0.5, f32::MAX);
    loop {
        let v = ((of[0] * t + of[1]) * t + of[2]) * t;
        if closest > (v - at).abs() {
            (closest, best) = ((v - at).abs(), t);
        }
        let next = t + if v < at { step } else { -step };
        if closest <= 0.25 || next == t {
            return best;
        }
        (t, step) = (next, step * 0.5);
    }
}
