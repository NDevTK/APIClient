//! SVG 2 §9.3 Path data as the path that they say.

use raster::arc::Arc;
use raster::path::{Path, Point, Step};
use renderer_css::svg_path::{self, Segment};

/// The path of some segments.
pub fn path_of(segments: &[Segment]) -> Path {
    let (mut path, mut begin, mut at) = (Path::new(), Point::default(), Point::default());
    // The control point that a smooth curve behind it mirrors, and the kind of the curve it is of.
    let mut last = (b'M', Point::default());
    for segment in svg_path::absolute(segments) {
        let a = segment.arguments;
        let spot = |i: usize| Point::new(a[i], a[i + 1]);
        let mirrored = |kind: u8| match last.0 == kind {
            true => at + (at - last.1),
            false => at,
        };
        let (kind, control, to) = match segment.command {
            b'M' => {
                begin = spot(0);
                path.move_to(begin);
                (b'M', begin, begin)
            }
            b'Z' => {
                path.close();
                (b'Z', begin, begin)
            }
            b'H' => (b'L', at, Point::new(a[0], at.y)),
            b'V' => (b'L', at, Point::new(at.x, a[0])),
            b'L' => (b'L', at, spot(0)),
            b'C' => {
                path.go(Step::Cubic([spot(0), spot(2), spot(4)]));
                (b'C', spot(2), spot(4))
            }
            b'S' => {
                path.go(Step::Cubic([mirrored(b'C'), spot(0), spot(2)]));
                (b'C', spot(0), spot(2))
            }
            b'Q' => {
                path.go(Step::Quadratic([spot(0), spot(2)]));
                (b'Q', spot(0), spot(2))
            }
            b'T' => {
                let control = mirrored(b'Q');
                path.go(Step::Quadratic([control, spot(0)]));
                (b'Q', control, spot(0))
            }
            _ => {
                let arc = Arc {
                    radii: [a[0], a[1]],
                    angle: a[2],
                    is_large: a[3] != 0.0,
                    is_clockwise: a[4] != 0.0,
                };
                path.arc_to(&arc, spot(5));
                (b'A', at, spot(5))
            }
        };
        if kind == b'L' {
            path.line_to(to);
        }
        (last, at) = ((kind, control), to);
    }
    path
}

/// The path of a text, up to where that is in error: §9.5.4.
pub fn path(data: &[u16]) -> Path {
    path_of(&svg_path::begun(data).0)
}
