//! Draws planes that are turned in space beside the pixels of Chrome 159, which `renderer/paint/tests/pictures.mjs --in raster/tests/planes
//! --cases` recorded of `planes/planes.html`: the same boxes stand here.

use raster::filter::{Filter, Filters, Plane};
use raster::list::{Group, Item, List, Paint, Picture, Place, Shape, Transform};
use raster::matrix::Matrix;
use raster::mode::Mode;
use raster::path::{Area, Rect};
use raster::projective::Projective;
use raster::{Pixel, Tile};

const SIDE: i32 = 200;

/// `perspective(far) rotateX(down) rotateY(across)`, the angles in degrees.
fn turned(far: f64, down: f64, across: f64) -> Projective {
    let ([a, b], [c, d]) = [down, across]
        .map(|of: f64| {
            let (sin, cos) = of.to_radians().sin_cos();
            [sin, cos]
        })
        .into();
    // The columns of x and y, of which the depth is what a point is divided by.
    let (x, y) = ([d, a * c, -b * c], [0.0, b, a]);
    let row = |at: usize| [x[at], y[at], 0.0];
    Projective([row(0), row(1), [-x[2] / far, -y[2] / far, 1.0]])
}

fn planes() -> List {
    let all = [
        ([10.0, 10.0], turned(100.0, 0.0, 40.0)),
        ([90.0, 10.0], turned(100.0, -50.0, -30.0)),
        ([10.0, 70.0], turned(40.0, 0.0, -60.0)),
    ];
    let mut list = List::default();
    for (at, ([x, y], matrix)) in (0..).zip(all) {
        list.transforms.push(Transform {
            parent: None,
            matrix: Matrix::shift(x, y),
        });
        let within = Rect::new(0.0, 0.0, 60.0, 40.0);
        let plane = Plane { matrix, within };
        list.groups.push(Group {
            parent: None,
            opacity: 1.0,
            begins_below: false,
            is_light: false,
            filters: Some(Box::new(Filters {
                transform: Some(at),
                steps: vec![Filter::Plane(Box::new(plane))],
            })),
            backdrop: None,
            mode: Mode::SrcOver,
            clip: None,
        });
        let boxes = [
            ([0.0, 0.0], [0xCC, 0, 0, 255]),
            ([30.0, 0.0], [0, 0xAA, 0, 255]),
            ([0.0, 20.0], [0, 0, 0xCC, 255]),
            ([30.0, 20.0], [0xFF, 0xCC, 0, 0x88]),
        ];
        let place = Place {
            group: Some(at),
            ..Place::default()
        };
        for ([left, top], color) in boxes {
            list.put(
                place,
                Item {
                    shape: Shape::Rect(Rect::new(left, top, left + 30.0, top + 20.0)),
                    paint: Paint::Color(color),
                    mode: Mode::SrcOver,
                },
            );
        }
    }
    list
}

fn drawn(picture: &Picture<&List>, area: Area) -> Tile {
    let mut tile = Tile::new(area);
    tile.pixels.fill([255; 4]);
    picture.draw(&mut tile);
    tile
}

const WHOLE: Area = Area {
    left: 0,
    top: 0,
    right: SIDE,
    bottom: SIDE,
};

fn chromes() -> Vec<Pixel> {
    let runs = include_str!("planes/planes.txt").lines().skip(1);
    let runs = runs.flat_map(|line| line.split(' ')).flat_map(|run| {
        let (color, count) = run.split_once('*').unwrap_or((run, "1"));
        let [_, r, g, b] = u32::from_str_radix(color, 16)
            .expect("a colour")
            .to_be_bytes();
        std::iter::repeat_n([r, g, b, 255], count.parse().expect("a count"))
    });
    runs.collect()
}

/// Within so many of 255, the numbers of Skia's pipeline being of less precision.
const NEAR: u8 = 2;

#[test]
fn a_turned_plane_is_that_of_chrome() {
    let list = planes();
    let own = drawn(&Picture::new(&list, WHOLE), WHOLE);
    let mut off = Vec::new();
    for (at, (own, other)) in own.pixels.iter().zip(chromes()).enumerate() {
        let by = (0..3).map(|of| own[of].abs_diff(other[of])).max();
        if by > Some(NEAR) {
            off.push((at as i32 % SIDE, at as i32 / SIDE, *own, other));
        }
    }
    let first = &off[..off.len().min(20)];
    assert!(off.is_empty(), "{} pixels: {first:?}", off.len());
}

/// A plane drawn in tiles is the one that is drawn at once.
#[test]
fn tiles_are_parts_of_a_plane() {
    let list = planes();
    let picture = Picture::new(&list, WHOLE);
    let whole = drawn(&picture, WHOLE);
    for at in 0..100 {
        let (left, top) = (at % 10 * 20, at / 10 * 20);
        let area = Area {
            left,
            top,
            right: left + 20,
            bottom: top + 20,
        };
        let is_same = drawn(&picture, area).pixels == whole.piece(area).pixels;
        assert!(is_same, "at {left} {top}");
    }
}
