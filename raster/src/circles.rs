//! The gradient between two circles: `SkConicalGradient.cpp`, whose place at a point is that of the largest circle through it.

use crate::lanes::{Lanes, lanes};
use crate::matrix::{Matrix, NEARLY};
use crate::path::Point;

/// How the place comes of a point behind the map to the unit.
#[derive(Clone, Copy, Debug)]
enum Kind {
    /// Circles about one point: times the distance from there, plus.
    Around(f32, f32),
    /// Circles of one size, by the square of their radius.
    Strip(f32),
    Focal(Focal),
}

/// Circles that grow, seen from the point where they are nothing.
#[derive(Clone, Copy, Debug)]
struct Focal {
    /// Where that is, the first middle being 0 and the second one 1.
    at: f32,
    /// The second radius in the coordinates that begin there.
    radius: f32,
    is_swapped: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Circles {
    kind: Kind,
}

fn is_nothing(v: f32) -> bool {
    v.abs() <= NEARLY
}

/// The map to coordinates in which the first point is 0 and the second one 1 on the axis.
pub fn to_axis(from: Point, to: Point) -> Matrix {
    let (x, y) = (to.x - from.x, to.y - from.y);
    let by = 1.0 / (x * x + y * y).sqrt();
    let (x, y) = (x * by, y * by);
    let (sine, cosine) = (-y, x);
    let rest = 1.0 - cosine;
    let turn = Matrix {
        a: cosine,
        c: -sine,
        e: sine * from.y + rest * from.x + -from.x,
        b: sine,
        d: cosine,
        f: -sine * from.x + rest * from.y + -from.y,
    };
    Matrix::scale(by, by).after(&turn)
}

impl Circles {
    /// With the map to its unit. None where both circles are the same.
    pub fn new([from, to]: [Point; 2], [first, last]: [f32; 2]) -> Option<(Circles, Matrix)> {
        let (x, y) = (to.x - from.x, to.y - from.y);
        let far = (x * x + y * y).sqrt();
        if is_nothing(far) {
            let most = first.max(last);
            if is_nothing(most) || is_nothing(first - last) {
                return None;
            }
            let by = 1.0 / most;
            let map = Matrix::scale(by, by).after(&Matrix::shift(-to.x, -to.y));
            let grows = last - first;
            let kind = Kind::Around(most / grows, -first / grows);
            return Some((Circles { kind }, map));
        }
        let map = to_axis(from, to);
        if is_nothing(first - last) {
            let radius = first / far;
            let kind = Kind::Strip(radius * radius);
            return Some((Circles { kind }, map));
        }
        let (focal, map) = Focal::new([first / far, last / far], map);
        let kind = Kind::Focal(focal);
        Some((Circles { kind }, map))
    }

    /// The place at each point, not a number where no circle goes through it.
    #[inline(always)]
    pub fn places<const N: usize>(&self, x: &Lanes<N>, y: &Lanes<N>) -> Lanes<N> {
        let far = |i: usize| (x[i] * x[i] + y[i] * y[i]).sqrt();
        match self.kind {
            Kind::Around(by, plus) => lanes(|i| far(i) * by + plus),
            Kind::Strip(square) => lanes(|i| x[i] + (square - y[i] * y[i]).sqrt()),
            Kind::Focal(focal) => lanes(|i| focal.place(x[i], y[i])),
        }
    }
}

impl Focal {
    fn new([mut first, mut last]: [f32; 2], mut map: Matrix) -> (Focal, Matrix) {
        let mut at = first / (first - last);
        let is_swapped = is_nothing(at - 1.0);
        if is_swapped {
            map = Matrix::scale(-1.0, 1.0).after(&Matrix::shift(-1.0, 0.0).after(&map));
            std::mem::swap(&mut first, &mut last);
            at = 0.0;
        }
        let by = 1.0 / (1.0 - at);
        map = Matrix {
            e: -at * by,
            ..Matrix::scale(by, by)
        }
        .after(&map);
        let focal = Focal {
            at,
            radius: last / (1.0 - at).abs(),
            is_swapped,
        };
        let square = focal.radius * focal.radius - 1.0;
        let shorter = match focal.is_on_circle() {
            true => Matrix::scale(0.5, 0.5),
            false => Matrix::scale(focal.radius / square, 1.0 / square.abs().sqrt()),
        };
        let whole = (1.0 - at).abs();
        let whole = Matrix::scale(whole, whole);
        (focal, whole.after(&shorter.after(&map)))
    }

    fn is_on_circle(&self) -> bool {
        is_nothing(1.0 - self.radius)
    }

    #[inline(always)]
    fn place(&self, x: f32, y: f32) -> f32 {
        let is_well = !self.is_on_circle() && self.radius > 1.0;
        let is_behind = 1.0 - self.at < 0.0;
        let less = x * (1.0 / self.radius);
        let mut place = match () {
            () if self.is_on_circle() => x + y * y / x,
            () if is_well => (x * x + y * y).sqrt() - less,
            () if self.is_swapped || is_behind => -(x * x - y * y).sqrt() - less,
            () => (x * x - y * y).sqrt() - less,
        };
        if !is_well && (place.is_nan() || place <= 0.0) {
            return f32::NAN;
        }
        if is_behind {
            place = -place;
        }
        if !is_nothing(self.at) {
            place += self.at;
        }
        if self.is_swapped { 1.0 - place } else { place }
    }
}
