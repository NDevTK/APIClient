//! css-transforms-2 §7.2 3D Transform Rendering: a picture in a plane that is not the screen's is drawn flat, and each pixel of the screen has
//! what is behind its middle there. As Chrome 159's compositor draws a layer in software: between the four pixels around, those at the edge of
//! the picture again beyond it, and its sides covered as those of a path. (Chrome leaves them uncovered too where a layer is partly beside the
//! window or has several tiles, by which a picture would be another as the page is scrolled.)
//!
//! Residual. Not covered: a picture that is seen from so near its side that very much of it is behind one tile, all of which is drawn for that.
//! The next diff builds: smaller pictures of what is far. Absence shows as: a floor to the horizon that takes long to draw, and that glitters.
//! And one that is higher or wider on the screen than two of the squares of a picture, of which the rest is empty.

use crate::list::{SQUARE, Shape, draw_shape};
use crate::matrix::Matrix;
use crate::middle;
use crate::mode::Mode;
use crate::path::{Area, Path, Rect, Rule};
use crate::projective::Projective;
use crate::rows::Sink;
use crate::tile::{Ink, Painter, Pixel, Tile};

/// A rectangle of a picture, and where its plane is in the space of the filter.
#[derive(Clone, PartialEq, Debug)]
pub struct Plane {
    pub matrix: Projective,
    pub within: Rect,
    /// The part of that space that it is seen in: see `space::Piece`.
    pub cut: Option<Path>,
}

pub(super) struct Seen {
    back: Projective,
    /// Where it is on the screen.
    shape: Shape,
    /// See `Plane`.
    cut: Option<Path>,
    /// The pixels around that in the picture, and around those of the cut. An edge is rounded by the area that it is drawn in, so that is no tile's.
    pub(super) around: Area,
    /// Where the coordinates of the shape begin: see `list::SQUARE`.
    origin: [i32; 2],
    /// The whole pixels around the rectangle in the plane.
    within: Area,
}

impl Seen {
    /// None of a plane that is seen from its side, and of one beside the picture. `matrix` leads from the space of the filter to the screen.
    pub fn new(of: &Plane, matrix: &Matrix, picture: Area) -> Option<Seen> {
        let whole = Projective::from(*matrix).after(&of.matrix);
        let back = whole.inverse()?;
        let path = whole.seen(of.within);
        let Area {
            left,
            top,
            right,
            bottom,
        } = path.bounds()?.outside();
        let around = Area {
            left: left.saturating_sub(1),
            top: top.saturating_sub(1),
            right: right.saturating_add(1),
            bottom: bottom.saturating_add(1),
        };
        let around = around.meet(picture);
        let origin = [around.left, around.top].map(|at| at.div_euclid(SQUARE) * SQUARE);
        let [x, y] = origin;
        let most = Area {
            left: x,
            top: y,
            right: x + 2 * SQUARE - 1,
            bottom: y + 2 * SQUARE - 1,
        };
        let shift = Matrix::shift(-x as f32, -y as f32);
        let path = path.mapped(&shift);
        let cut = of.cut.as_ref().map(|cut| cut.mapped(&shift.after(matrix)));
        let mut around = around.meet(most);
        if let Some(cut) = &cut {
            let mut pixels = Pixels::default();
            middle::fill_path(cut, Rule::NonZero, around.shifted(-x, -y), &mut pixels);
            around = around.meet(pixels.around.shifted(x, y));
        }
        (!around.is_empty()).then(|| Seen {
            back,
            // Chrome covers the sides of a layer only where all of it is shown at once.
            shape: match whole.is_before(of.within) {
                true => Shape::Path(path, Rule::NonZero),
                false => Shape::Sharp(path, Rule::NonZero),
            },
            cut,
            around,
            origin,
            within: of.within.outside(),
        })
    }

    /// Where the middle of a pixel is in the picture, counted from the middle of its first one. None for what is behind the eye.
    fn place(&self, x: f64, y: f64) -> Option<[f64; 2]> {
        let [x, y, by] = self.back.whole([x, y]);
        (by > 0.0).then_some([x / by - 0.5, y / by - 0.5])
    }

    /// Of which area the picture is needed for one of the screen.
    pub fn reads(&self, area: Area) -> Area {
        let [left, top, right, bottom] =
            [area.left, area.top, area.right, area.bottom].map(f64::from);
        let corners = [[left, top], [right, top], [left, bottom], [right, bottom]];
        let mut around: Option<Rect> = None;
        for [x, y] in corners {
            // The line at which the plane is as far as can be goes through it.
            let Some([x, y]) = self.place(x, y) else {
                return self.within;
            };
            let [x, y] = [x as f32, y as f32];
            let own = Rect::new(x - 1.0, y - 1.0, x + 2.0, y + 2.0);
            around = Some(around.map_or(own, |around| around.with(own)));
        }
        around.map_or(self.within, |around| around.outside().meet(self.within))
    }

    /// The picture as an area of the screen has it.
    pub fn make(&self, from: &Tile, area: Area) -> Tile {
        let mut to = Tile::new(area);
        let seen = self.around.meet(area);
        if seen.is_empty() || from.area.is_empty() {
            return to;
        }
        let mut turned = Tile::new(seen);
        for y in seen.top..seen.bottom {
            let row = turned.row(y, seen.left, seen.right);
            for (x, pixel) in (seen.left..).zip(row) {
                if let Some(place) = self.place(f64::from(x) + 0.5, f64::from(y) + 0.5) {
                    *pixel = between(from, place);
                }
            }
        }
        if let Some(cut) = &self.cut {
            let mut within = Tile::new(seen);
            self.draw(
                &Shape::Sharp(cut.clone(), Rule::NonZero),
                &turned,
                &mut within,
            );
            turned = within;
        }
        self.draw(&self.shape, &turned, &mut to);
        to
    }

    fn draw(&self, shape: &Shape, from: &Tile, to: &mut Tile) {
        let [x, y] = self.origin;
        let mut painter = Painter {
            tile: to,
            ink: Ink::Layer(from, 255),
            origin: self.origin,
            mode: Mode::SrcOver,
            exact: [0.0; 4],
            has_stages: false,
        };
        let area = self.around.shifted(-x, -y);
        draw_shape(shape, &Matrix::IDENTITY, area, false, &mut painter);
    }
}

/// The pixels around all that a shape covers.
#[derive(Default)]
struct Pixels {
    pub(super) around: Area,
}

impl Sink for Pixels {
    fn row(&mut self, x: i32, y: i32, cover: &[u8]) {
        let area = Area {
            left: x,
            top: y,
            right: x + cover.len() as i32,
            bottom: y + 1,
        };
        self.block(area, 255);
    }

    fn block(&mut self, area: Area, _: u8) {
        self.around = match self.around.is_empty() {
            true => area,
            false => self.around.with(area),
        };
    }

    fn one(&mut self, x: i32, y: i32, cover: u8) {
        self.row(x, y, &[cover]);
    }
}

/// What is between the four pixels around a place, of which there is always one.
fn between(from: &Tile, place: [f64; 2]) -> Pixel {
    let Area {
        left,
        top,
        right,
        bottom,
    } = from.area;
    let along = |at: f64, first: i32, end: i32| {
        let at = at.clamp(f64::from(first), f64::from(end - 1));
        let own = at.floor();
        let next = (own as i32 + 1).min(end - 1);
        (own as i32, next, (at - own) as f32)
    };
    let ((x, next_x, right), (y, next_y, below)) =
        (along(place[0], left, right), along(place[1], top, bottom));
    let mix = |a: Pixel, b: Pixel, part: f32| -> [f32; 4] {
        std::array::from_fn(|i| f32::from(a[i]) * (1.0 - part) + f32::from(b[i]) * part)
    };
    let first = mix(from.at(x, y), from.at(next_x, y), right);
    let second = mix(from.at(x, next_y), from.at(next_x, next_y), right);
    std::array::from_fn(|i| (first[i] * (1.0 - below) + second[i] * below + 0.5) as u8)
}
