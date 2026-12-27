//! Affine maps, with the rounding of Skia's `SkMatrix.cpp`.

use crate::path::{Point, Rect};

/// An affine map, by its columns as canvas's `setTransform` names them.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Matrix {
    pub a: f32,
    pub b: f32,
    pub c: f32,
    pub d: f32,
    pub e: f32,
    pub f: f32,
}

/// ab + cd, rounded once.
fn products(a: f32, b: f32, c: f32, d: f32) -> f32 {
    (f64::from(a) * f64::from(b) + f64::from(c) * f64::from(d)) as f32
}

impl Matrix {
    pub const IDENTITY: Matrix = Matrix::scale(1.0, 1.0);

    pub const fn scale(x: f32, y: f32) -> Matrix {
        Matrix {
            a: x,
            b: 0.0,
            c: 0.0,
            d: y,
            e: 0.0,
            f: 0.0,
        }
    }

    pub const fn shift(x: f32, y: f32) -> Matrix {
        Matrix {
            e: x,
            f: y,
            ..Matrix::IDENTITY
        }
    }

    /// Whether it neither turns nor slants.
    pub fn is_straight(&self) -> bool {
        self.b == 0.0 && self.c == 0.0
    }

    /// Whether every rectangle stays one with sides along the axes.
    pub fn keeps_rects(&self) -> bool {
        self.is_straight() || self.a == 0.0 && self.d == 0.0
    }

    pub fn map(&self, p: Point) -> Point {
        if self.is_straight() {
            return Point::new(p.x * self.a + self.e, p.y * self.d + self.f);
        }
        Point::new(
            p.x * self.a + p.y * self.c + self.e,
            p.y * self.d + p.x * self.b + self.f,
        )
    }

    /// Of a map that keeps rectangles.
    pub fn map_rect(&self, r: Rect) -> Rect {
        let of = |x, y| self.map(Point::new(x, y));
        Rect::of(of(r.left, r.top), of(r.right, r.bottom))
    }

    /// The rectangle around where it has one.
    pub fn bounds(&self, r: Rect) -> Rect {
        if self.is_straight() {
            return self.map_rect(r);
        }
        let [first, others @ ..] = r.corners(self);
        let all = Rect::of(first, first);
        others.iter().fold(all, |all, p| all.with(Rect::of(*p, *p)))
    }

    /// The map that does the other first.
    pub fn after(&self, first: &Matrix) -> Matrix {
        if *self == Matrix::IDENTITY {
            return *first;
        }
        if *first == Matrix::IDENTITY {
            return *self;
        }
        let (m, n) = (self, first);
        if m.is_straight() && n.is_straight() {
            return Matrix {
                a: m.a * n.a,
                b: 0.0,
                c: 0.0,
                d: m.d * n.d,
                e: m.a * n.e + m.e,
                f: m.d * n.f + m.f,
            };
        }
        Matrix {
            a: products(m.a, n.a, m.c, n.b),
            c: products(m.a, n.c, m.c, n.d),
            e: products(m.a, n.e, m.c, n.f) + m.e,
            b: products(m.b, n.a, m.d, n.b),
            d: products(m.b, n.c, m.d, n.d),
            f: products(m.b, n.e, m.d, n.f) + m.f,
        }
    }

    pub fn inverse(&self) -> Option<Matrix> {
        let inverse = if self.is_straight() {
            let (x, y) = (1.0 / self.a, 1.0 / self.d);
            match self.a == 1.0 && self.d == 1.0 {
                true => Matrix::shift(-self.e, -self.f),
                false => Matrix {
                    e: -self.e * x,
                    f: -self.f * y,
                    ..Matrix::scale(x, y)
                },
            }
        } else {
            let of = [self.a, self.b, self.c, self.d, self.e, self.f];
            let [a, b, c, d, e, f] = of.map(f64::from);
            let size = a * d - c * b;
            if (size as f32).abs() <= NEARLY * NEARLY * NEARLY {
                return None;
            }
            let by = 1.0 / size;
            Matrix {
                a: (d * by) as f32,
                c: (-c * by) as f32,
                e: ((c * f - d * e) * by) as f32,
                b: (-b * by) as f32,
                d: (a * by) as f32,
                f: ((b * e - a * f) * by) as f32,
            }
        };
        let m = &inverse;
        let of = [m.a, m.b, m.c, m.d, m.e, m.f];
        of.iter().all(|v| v.is_finite()).then_some(inverse)
    }
}

/// Below this a difference is none.
pub const NEARLY: f32 = 1.0 / 4096.0;
