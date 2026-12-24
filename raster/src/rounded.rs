//! Rectangles with round corners as Skia's `SkRRect.cpp` and `SkPathRawShapes.cpp` have them, to the bit.

use crate::path::{Path, Point, Radii, Rect, Step};

/// The radii as SkRRect::scaleRadii has them: no two along a side are more than it is long, to the last bit.
fn fitted(rect: Rect, mut radii: Radii) -> Radii {
    let sides = [
        (rect.left, rect.right, [0, 1], 0),
        (rect.top, rect.bottom, [1, 2], 1),
        (rect.left, rect.right, [3, 2], 0),
        (rect.top, rect.bottom, [0, 3], 1),
    ];
    let scale = sides.iter().fold(1.0f64, |least, (from, to, of, axis)| {
        let sum: f64 = of.iter().map(|of| f64::from(radii[*of][*axis])).sum();
        let size = f64::from(*to) - f64::from(*from);
        if sum > size {
            least.min(size / sum)
        } else {
            least
        }
    });
    for (from, to, of, axis) in sides {
        let size = (f64::from(to) - f64::from(from)).min(f64::from(to - from));
        let mut own = of.map(|of| (f64::from(radii[of][axis]) * scale) as f32);
        if to - own[1] < from {
            own[1] = (to - from).next_down();
        }
        if from + own[0] > to {
            own[0] = (to - from).next_down();
        }
        if f64::from(own[0] + own[1]) > size {
            let most = usize::from(own[0] <= own[1]);
            let least = own[1 - most];
            own[most] = (size - f64::from(least)) as f32;
            while f64::from(own[most] + least) > size && own[most] > 0.0 {
                own[most] = own[most].next_down();
            }
        }
        for (of, own) in of.into_iter().zip(own) {
            radii[of][axis] = own;
        }
    }
    radii
}

impl Path {
    /// Adds the contour of a rectangle whose corners are quarters of ellipses.
    pub fn add_rounded(&mut self, rect: Rect, radii: Radii) {
        const QUARTER: f32 = std::f32::consts::FRAC_1_SQRT_2;
        let was_empty = self.steps().is_empty();
        let Rect {
            left,
            top,
            right,
            bottom,
        } = rect;
        let [upper_left, upper_right, lower_right, lower_left] = fitted(rect, radii);
        let p = Point::new;
        self.move_to(p(left, bottom - lower_left[1]));
        self.line_to(p(left, top + upper_left[1]));
        let mut corner = |corner: Point, to: Point, next: Point| {
            self.go(Step::Conic([corner, to], QUARTER));
            self.line_to(next);
        };
        corner(
            p(left, top),
            p(left + upper_left[0], top),
            p(right - upper_right[0], top),
        );
        corner(
            p(right, top),
            p(right, top + upper_right[1]),
            p(right, bottom - lower_right[1]),
        );
        corner(
            p(right, bottom),
            p(right - lower_right[0], bottom),
            p(left + lower_left[0], bottom),
        );
        self.go(Step::Conic(
            [p(left, bottom), p(left, bottom - lower_left[1])],
            QUARTER,
        ));
        self.close();
        self.is_known_convex = was_empty;
    }
}
