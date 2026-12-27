//! Parts of ovals as conics: `SkPath::arcTo` of an oval and two angles, with `SkConic::BuildUnitArc`.

use raster::matrix::Matrix;
use raster::path::{Path, Point, Rect, Step};
use std::f32::consts::{FRAC_1_SQRT_2, PI};

/// What Skia takes for nothing.
const NEARLY: f32 = 1.0 / 4096.0;

fn sine(angle: f32) -> f32 {
    math::sin(f64::from(angle)) as f32
}

fn cosine(angle: f32) -> f32 {
    math::cos(f64::from(angle)) as f32
}

fn snapped(v: f32) -> f32 {
    if v.abs() <= NEARLY { 0.0 } else { v }
}

fn unit(angle: f32) -> Point {
    Point::new(snapped(cosine(angle)), snapped(sine(angle)))
}

fn radians(degrees: f32) -> f32 {
    degrees * (PI / 180.0)
}

/// The conics that go around the unit circle from the right for as far as `end` is, each by its points and weight, a quarter at most.
fn quarters(end: Point, is_clockwise: bool) -> Vec<([Point; 3], f32)> {
    let (x, y) = (end.x, end.y);
    if y.abs() <= NEARLY && x > 0.0 && (y >= 0.0 && is_clockwise || y <= 0.0 && !is_clockwise) {
        return Vec::new();
    }
    let y = if is_clockwise { y } else { -y };
    let count = match () {
        () if y == 0.0 => 2,
        () if x == 0.0 => {
            if y > 0.0 {
                1
            } else {
                3
            }
        }
        () => 2 * usize::from(y < 0.0) + usize::from((x < 0.0) != (y < 0.0)),
    };
    let around = [
        (1.0, 0.0),
        (1.0, 1.0),
        (0.0, 1.0),
        (-1.0, 1.0),
        (-1.0, 0.0),
        (-1.0, -1.0),
        (0.0, -1.0),
        (1.0, -1.0),
        (1.0, 0.0),
    ];
    let at = |i: usize| Point::new(around[i].0, around[i].1);
    let mut all: Vec<_> = (0..count)
        .map(|i| ([at(2 * i), at(2 * i + 1), at(2 * i + 2)], FRAC_1_SQRT_2))
        .collect();
    let (last, end) = (at(2 * count), Point::new(x, y));
    let cosine = last.x * end.x + last.y * end.y;
    if cosine < 1.0 {
        // The control point is on the line between the two directions.
        let weight = ((1.0 + cosine) / 2.0).sqrt();
        let (off_x, off_y) = (last.x + end.x, last.y + end.y);
        let by = f64::from(1.0 / weight)
            / (f64::from(off_x) * f64::from(off_x) + f64::from(off_y) * f64::from(off_y)).sqrt();
        let off = Point::new(
            (f64::from(off_x) * by) as f32,
            (f64::from(off_y) * by) as f32,
        );
        if (last.x - off.x).abs() > NEARLY || (last.y - off.y).abs() > NEARLY {
            all.push(([last, off, end], weight));
        }
    }
    all
}

/// Goes along the oval that fills a rectangle, by angles in degrees, with a line to where that begins.
pub fn along(path: &mut Path, oval: Rect, start: f32, sweep: f32) {
    let (width, height) = (oval.right - oval.left, oval.bottom - oval.top);
    if width < 0.0 || height < 0.0 {
        return;
    }
    let middle = Point::new(
        oval.left * 0.5 + oval.right * 0.5,
        oval.top * 0.5 + oval.bottom * 0.5,
    );
    let begins = path.steps().is_empty();
    let put = |path: &mut Path, to: Point| {
        let is_there =
            |last: Point| (last.x - to.x).abs() <= NEARLY && (last.y - to.y).abs() <= NEARLY;
        match () {
            () if begins => path.move_to(to),
            () if path.last().is_some_and(is_there) => {}
            () => path.line_to(to),
        }
    };
    if sweep == 0.0 && (start == 0.0 || start == 360.0) || width == 0.0 && height == 0.0 {
        return put(path, Point::new(oval.right, middle.y));
    }
    let (from, mut end) = (radians(start), radians(start + sweep));
    let (first, mut last) = (unit(from), unit(end));
    if first == last {
        // One that is nearly whole goes on.
        if sweep.abs() < 360.0 && sweep.abs() > 359.0 {
            while first == last {
                end -= (1.0f32 / 512.0).copysign(sweep);
                last = unit(end);
            }
        } else {
            let end = radians(start + sweep);
            let to = Point::new(
                middle.x + width / 2.0 * cosine(end),
                middle.y + height / 2.0 * sine(end),
            );
            return put(path, to);
        }
    }
    let is_clockwise = sweep > 0.0;
    let turned = Point::new(
        first.x * last.x + first.y * last.y,
        first.x * last.y - first.y * last.x,
    );
    let own = Matrix {
        e: middle.x,
        f: middle.y,
        ..Matrix::scale(width / 2.0, height / 2.0)
    };
    let turn = Matrix {
        a: first.x,
        b: first.y,
        c: -first.y,
        d: first.x,
        e: 0.0,
        f: 0.0,
    };
    let turn = match is_clockwise {
        true => turn,
        false => turn.after(&Matrix::scale(1.0, -1.0)),
    };
    let onto = own.after(&turn);
    let all = quarters(turned, is_clockwise);
    let Some((points, _)) = all.first() else {
        return put(path, own.map(last));
    };
    put(path, onto.map(points[0]));
    for ([_, control, to], weight) in all {
        path.go(Step::Conic([control, to].map(|p| onto.map(p)), weight));
    }
}
