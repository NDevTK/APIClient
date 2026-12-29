//! Signs whose shapes are Chromium's vector icons, in a square of 16 with the origin at its upper left corner: `globe_old.icon` and `add_old.icon` of
//! components/vector_icons, and `close_tab_chrome_refresh_old.icon` of chrome/app/vector_icons, with their arcs as cubic curves.

use raster::path::{Point, Step};

const fn curve([a, b, c]: [[f32; 2]; 3]) -> Step {
    Step::Cubic([
        Point::new(a[0], a[1]),
        Point::new(b[0], b[1]),
        Point::new(c[0], c[1]),
    ])
}

/// A page without an icon of its own: that one as large as Chrome's `default_favicon.png` has it, whose circle is 14 wide.
#[rustfmt::skip]
pub const GLOBE: [Step; 50] = [
    Step::Move(Point::new(8.0, 15.01)),
    curve([[7.04, 15.01], [6.12, 14.83], [5.28, 14.46]]),
    curve([[4.44, 14.11], [3.69, 13.61], [3.05, 12.96]]),
    curve([[2.4, 12.32], [1.9, 11.57], [1.55, 10.73]]),
    curve([[1.18, 9.87], [0.99, 8.94], [1.0, 8.0]]),
    curve([[1.0, 7.02], [1.18, 6.12], [1.55, 5.28]]),
    curve([[1.9, 4.44], [2.4, 3.69], [3.05, 3.05]]),
    curve([[3.69, 2.4], [4.44, 1.9], [5.28, 1.55]]),
    curve([[6.15, 1.18], [7.07, 0.99], [8.01, 1.0]]),
    curve([[8.99, 1.0], [9.89, 1.18], [10.73, 1.55]]),
    curve([[11.58, 1.91], [12.32, 2.4], [12.95, 3.05]]),
    curve([[13.6, 3.69], [14.1, 4.44], [14.45, 5.28]]),
    curve([[14.82, 6.13], [15.01, 7.07], [15.0, 8.0]]),
    curve([[15.0, 8.96], [14.82, 9.88], [14.45, 10.72]]),
    curve([[14.1, 11.56], [13.6, 12.31], [12.95, 12.95]]),
    curve([[12.31, 13.6], [11.56, 14.1], [10.72, 14.45]]),
    curve([[9.87, 14.82], [8.93, 15.01], [8.0, 15.0]]),
    Step::Move(Point::new(8.0, 13.52)),
    curve([[9.39, 13.52], [10.59, 13.08], [11.61, 12.18]]),
    curve([[12.61, 11.33], [13.26, 10.15], [13.46, 8.86]]),
    curve([[13.46, 8.88], [13.46, 8.9], [13.46, 8.92]]),
    Step::Line(Point::new(13.46, 8.98)),
    curve([[13.34, 9.02], [13.22, 9.05], [13.09, 9.07]]),
    curve([[12.97, 9.09], [12.85, 9.1], [12.71, 9.1]]),
    Step::Line(Point::new(10.17, 9.1)),
    curve([[9.81, 9.1], [9.47, 8.96], [9.22, 8.71]]),
    curve([[8.96, 8.46], [8.83, 8.12], [8.84, 7.76]]),
    Step::Line(Point::new(8.84, 6.89)),
    Step::Line(Point::new(5.72, 6.89)),
    Step::Line(Point::new(5.72, 5.15)),
    curve([[5.72, 4.78], [5.86, 4.46], [6.11, 4.21]]),
    curve([[6.38, 3.94], [6.69, 3.81], [7.06, 3.81]]),
    Step::Line(Point::new(7.94, 3.81)),
    Step::Line(Point::new(7.94, 3.38)),
    curve([[7.94, 3.2], [7.97, 3.03], [8.03, 2.87]]),
    curve([[8.09, 2.73], [8.17, 2.6], [8.29, 2.49]]),
    curve([[8.24, 2.48], [8.17, 2.48], [8.12, 2.48]]),
    Step::Line(Point::new(8.0, 2.48)),
    curve([[6.47, 2.48], [5.16, 3.02], [4.09, 4.09]]),
    curve([[3.02, 5.16], [2.48, 6.47], [2.48, 8.0]]),
    curve([[2.48, 8.01], [2.48, 8.03], [2.48, 8.04]]),
    Step::Line(Point::new(2.48, 8.09)),
    Step::Line(Point::new(6.08, 8.09)),
    curve([[6.83, 8.09], [7.46, 8.34], [7.98, 8.87]]),
    curve([[8.49, 9.38], [8.76, 10.02], [8.76, 10.77]]),
    Step::Line(Point::new(8.76, 11.64)),
    Step::Line(Point::new(6.1, 11.64)),
    Step::Line(Point::new(6.1, 13.2)),
    curve([[6.39, 13.32], [6.7, 13.39], [7.01, 13.45]]),
    curve([[7.32, 13.5], [7.66, 13.52], [7.99, 13.52]]),
];

/// Closes a tab.
#[rustfmt::skip]
pub const CROSS: [Step; 10] = [
    Step::Move(Point::new(10.94, 4.0)),
    Step::Line(Point::new(4.0, 10.94)),
    Step::Line(Point::new(5.06, 12.0)),
    Step::Line(Point::new(12.0, 5.07)),
    Step::Line(Point::new(10.94, 4.0)),
    Step::Move(Point::new(5.06, 4.0)),
    Step::Line(Point::new(4.0, 5.06)),
    Step::Line(Point::new(10.94, 12.0)),
    Step::Line(Point::new(12.0, 10.93)),
    Step::Line(Point::new(5.06, 4.0)),
];

/// Opens one.
#[rustfmt::skip]
pub const PLUS: [Step; 13] = [
    Step::Move(Point::new(13.0, 7.2)),
    Step::Line(Point::new(8.8, 7.2)),
    Step::Line(Point::new(8.8, 3.0)),
    Step::Line(Point::new(7.2, 3.0)),
    Step::Line(Point::new(7.2, 7.2)),
    Step::Line(Point::new(3.0, 7.2)),
    Step::Line(Point::new(3.0, 8.9)),
    Step::Line(Point::new(7.2, 8.9)),
    Step::Line(Point::new(7.2, 13.0)),
    Step::Line(Point::new(8.9, 13.0)),
    Step::Line(Point::new(8.9, 8.8)),
    Step::Line(Point::new(13.0, 8.8)),
    Step::Line(Point::new(13.0, 7.2)),
];
