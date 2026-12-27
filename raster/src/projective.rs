//! Maps of a plane as an eye sees it that is not in front of it: a plane in space (css-transforms-2) without the depth of its points.

use crate::matrix::Matrix;
use crate::path::{Path, Point, Rect};

/// By rows, the last of which is what a point is divided by.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Projective(pub [[f64; 3]; 3]);

/// What is nearer to the eye than this is behind it: SkPathPriv::PerspectiveClip's kW0PlaneDistance.
const NEAREST: f64 = 1.0 / 16384.0;

/// So much smaller a plane is seen as a line.
const LEAST: f64 = 1e-12;

impl From<Matrix> for Projective {
    fn from(of: Matrix) -> Projective {
        let row = |x: f32, y: f32, by: f32| [x, y, by].map(f64::from);
        Projective([
            row(of.a, of.c, of.e),
            row(of.b, of.d, of.f),
            [0.0, 0.0, 1.0],
        ])
    }
}

impl Projective {
    /// The map that does the other first.
    pub fn after(&self, first: &Projective) -> Projective {
        let (Projective(own), Projective(first)) = (self, first);
        Projective(own.map(|row| {
            std::array::from_fn(|column| (0..3).map(|at| row[at] * first[at][column]).sum())
        }))
    }

    /// The map back, by which what is before the eye has a last number above nothing. None of a plane that is seen from its side.
    pub fn inverse(&self) -> Option<Projective> {
        let Projective(m) = self;
        // The two rows or columns beside one, in their order around.
        let beside = |at: usize| [(at + 1) % 3, (at + 2) % 3];
        let part = |row: usize, column: usize| {
            let ([a, b], [c, d]) = (beside(row), beside(column));
            m[a][c] * m[b][d] - m[a][d] * m[b][c]
        };
        let size: f64 = (0..3).map(|column| m[0][column] * part(0, column)).sum();
        if size.abs() < LEAST {
            return None;
        }
        let by = 1.0 / size;
        let inverse =
            std::array::from_fn(|row| std::array::from_fn(|column| part(column, row) * by));
        let is_whole = inverse.iter().flatten().all(|v: &f64| v.is_finite());
        is_whole.then_some(Projective(inverse))
    }

    /// A point before it is divided by the last number.
    pub(crate) fn whole(&self, [x, y]: [f64; 2]) -> [f64; 3] {
        self.0.map(|row| row[0] * x + row[1] * y + row[2])
    }

    fn corners(&self, of: Rect) -> [[f64; 3]; 4] {
        let corners = [
            [of.left, of.top],
            [of.right, of.top],
            [of.right, of.bottom],
            [of.left, of.bottom],
        ];
        corners.map(|corner| self.whole(corner.map(f64::from)))
    }

    /// Whether all of a rectangle is before the eye.
    pub fn is_before(&self, of: Rect) -> bool {
        self.corners(of).iter().all(|of| of[2] >= NEAREST)
    }

    /// Where a rectangle is seen: as much of it as is before the eye. No path where nothing is.
    pub fn seen(&self, of: Rect) -> Path {
        let corners = self.corners(of);
        let mut path = Path::new();
        let mut put = |[x, y, by]: [f64; 3]| {
            let to = Point::new((x / by) as f32, (y / by) as f32);
            match path.last() {
                None => path.move_to(to),
                Some(_) => path.line_to(to),
            }
        };
        for (at, from) in corners.iter().enumerate() {
            let to = &corners[(at + 1) % 4];
            let [is_in, is_next_in] = [from, to].map(|of| of[2] >= NEAREST);
            if is_in {
                put(*from);
            }
            if is_in != is_next_in {
                let part = (NEAREST - from[2]) / (to[2] - from[2]);
                put(std::array::from_fn(|i| from[i] + (to[i] - from[i]) * part));
            }
        }
        if path.last().is_some() {
            path.close();
        }
        path
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A plane that is turned around its left side by an angle, seen from 100 pixels before its corner.
    fn turned(degrees: f64) -> Projective {
        let (sin, cos) = degrees.to_radians().sin_cos();
        Projective([[cos, 0.0, 0.0], [0.0, 1.0, 0.0], [sin / 100.0, 0.0, 1.0]])
    }

    #[test]
    fn a_map_and_its_way_back_are_none() {
        let of = turned(40.0).after(&Matrix::shift(20.0, 7.0).into());
        let both = of.inverse().expect("it is seen").after(&of);
        for (row, column) in (0..9).map(|at| (at / 3, at % 3)) {
            let one = f64::from(u8::from(row == column));
            assert!((both.0[row][column] - one).abs() < 1e-12);
        }
        assert_eq!(turned(90.0).inverse(), None);
    }

    #[test]
    fn what_is_behind_the_eye_is_not_seen() {
        let of = Rect::new(0.0, 0.0, 400.0, 50.0);
        let far = turned(30.0).seen(of).bounds().expect("it is there");
        assert!(far.right > 115.0 && far.right < 116.0, "{far:?}");
        assert_eq!(far.bottom, 50.0);
        // It comes to the eye after 200 pixels and is behind it from there on.
        let near = turned(-30.0).seen(of).bounds().expect("a part is there");
        assert!(near.left == 0.0 && near.right > 1e6, "{near:?}");
        let behind = turned(-30.0).seen(Rect::new(210.0, 0.0, 400.0, 50.0));
        assert_eq!(behind.bounds(), None);
    }
}
