//! Draws planes that are turned in space, alone and with others in one, beside the pixels of Chrome 159, which
//! `renderer/paint/tests/pictures.mjs --in raster/tests/planes --cases` recorded of the pages in `planes/`: the same boxes stand here.

use raster::filter::{Filter, Filters, Plane};
use raster::list::{Group, Item, List, Node, Paint, Picture, Place, Shape, Transform};
use raster::matrix::Matrix;
use raster::mode::Mode;
use raster::path::{Area, Rect};
use raster::projective::Projective;
use raster::space::{Piece, Space};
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

fn seen(transform: Node, plane: Plane) -> Group {
    Group {
        parent: None,
        opacity: 1.0,
        begins_below: false,
        is_light: false,
        filters: Some(Box::new(Filters {
            transform,
            steps: vec![Filter::Plane(Box::new(plane))],
        })),
        backdrop: None,
        mode: Mode::SrcOver,
        clip: None,
    }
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
        let plane = Plane {
            matrix,
            within,
            cut: None,
        };
        list.groups.push(seen(Some(at), plane));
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

fn chromes(text: &str) -> Vec<Pixel> {
    let runs = text.lines().skip(1);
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

/// The pixels that are another in Chrome, each with by how much.
fn others(list: &List, text: &str) -> Vec<([i32; 2], u8)> {
    let own = drawn(&Picture::new(list, WHOLE), WHOLE);
    let all = own.pixels.iter().zip(chromes(text)).zip(0..);
    let all = all.filter_map(|((own, other), at)| {
        let by = (0..3).map(|of| own[of].abs_diff(other[of])).max()?;
        (by > NEAR).then_some(([at % SIDE, at / SIDE], by))
    });
    all.collect()
}

#[test]
fn a_turned_plane_is_that_of_chrome() {
    assert_eq!(others(&planes(), include_str!("planes/planes.txt")), []);
}

/// By columns.
type Turn = [[f64; 4]; 4];

/// The maps of all of these, the last of which is done first.
fn all_of(maps: &[Turn]) -> Turn {
    let after = |then: Turn, first: &Turn| {
        first.map(|column| {
            std::array::from_fn(|row| (0..4).map(|at| then[at][row] * column[at]).sum())
        })
    };
    maps.iter().fold(shift(0.0, 0.0, 0.0), after)
}

fn shift(x: f64, y: f64, z: f64) -> Turn {
    [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [x, y, z, 1.0],
    ]
}

/// Around one of the axes, by degrees.
fn turn(axis: usize, degrees: f64) -> Turn {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let (next, last) = ((axis + 1) % 3, (axis + 2) % 3);
    let mut of = shift(0.0, 0.0, 0.0);
    (of[next][next], of[next][last]) = (cos, sin);
    (of[last][next], of[last][last]) = (-sin, cos);
    of
}

/// Around the middle of a box.
fn around(of: Turn) -> Turn {
    all_of(&[shift(30.0, 20.0, 0.0), of, shift(-30.0, -20.0, 0.0)])
}

/// `perspective` of the box around.
fn eye(far: f64) -> Turn {
    let mut of = shift(0.0, 0.0, 0.0);
    of[2][3] = -1.0 / far;
    around(of)
}

const RED: [u8; 4] = [0xCC, 0, 0, 255];
const BLUE: [u8; 4] = [0, 0, 0xCC, 255];
const GREEN: [u8; 4] = [0, 0xAA, 0, 0x88];

/// Puts boxes of 60 by 40 that share a space in the list, each by its colour and its map in that.
fn put(list: &mut List, space: Turn, boxes: &[([u8; 4], Turn)]) {
    let within = Rect::new(0.0, 0.0, 60.0, 40.0);
    let all = boxes.iter().map(|(_, of)| all_of(&[space, around(*of)]));
    let all: Vec<Turn> = all.collect();
    let mut order = Space::new(all.iter().map(|of| (of, within)));
    while order.step().is_some() {}
    for Piece { plane, within: cut } in order.pieces {
        let of = &all[plane];
        let matrix = Projective([0, 1, 3].map(|row| [0, 1, 3].map(|column| of[column][row])));
        let place = Place {
            group: Some(list.groups.len() as u32),
            ..Place::default()
        };
        let plane_of = Plane {
            matrix,
            within,
            cut,
        };
        list.groups.push(seen(None, plane_of));
        let item = Item {
            shape: Shape::Rect(within),
            paint: Paint::Color(boxes[plane].0),
            mode: Mode::SrcOver,
        };
        list.put(place, item);
    }
}

/// Planes that share a space are drawn in their order there, and those that go through each other in parts.
#[test]
fn planes_of_a_space_are_those_of_chrome() {
    let mut list = List::default();
    let flat = shift(0.0, 0.0, 0.0);
    let crossing = [(RED, turn(1, 40.0)), (BLUE, turn(1, -40.0))];
    let space = all_of(&[shift(20.0, 20.0, 0.0), eye(150.0)]);
    put(&mut list, space, &crossing);
    let three = [
        (BLUE, all_of(&[turn(1, 60.0), shift(0.0, 0.0, 4.0)])),
        (RED, turn(0, -50.0)),
        (GREEN, flat),
    ];
    let space = all_of(&[shift(110.0, 20.0, 0.0), eye(150.0), around(turn(0, 30.0))]);
    put(&mut list, space, &three);
    let near = [
        (RED, shift(0.0, 0.0, 10.0)),
        (BLUE, shift(10.0, 10.0, 0.0)),
        (GREEN, all_of(&[shift(20.0, -10.0, 0.0), turn(1, 20.0)])),
    ];
    put(&mut list, shift(20.0, 90.0, 0.0), &near);
    let turned = [
        (RED, flat),
        (BLUE, shift(10.0, 10.0, 0.0)),
        (GREEN, all_of(&[shift(-10.0, 20.0, 0.0), turn(1, 180.0)])),
    ];
    let space = all_of(&[shift(120.0, 90.0, 0.0), eye(150.0), around(turn(1, 150.0))]);
    put(&mut list, space, &turned);
    // There Chrome mixes nothing into the pixels at the right and the lower side of each plane, which make lines of one pixel.
    let others = others(&list, include_str!("planes/spaces.txt"));
    let most = others.iter().map(|(_, by)| *by).max();
    assert!(
        others.len() < 400 && most < Some(96),
        "{most:?} of {others:?}"
    );
}

/// The same with a group in each plane whose picture is laid on it half seen.
fn faded() -> List {
    let mut list = planes();
    for at in 0..list.groups.len() as u32 {
        list.groups.push(Group {
            parent: Some(at),
            opacity: 0.5,
            filters: None,
            ..list.groups[at as usize].clone()
        });
    }
    let count = list.groups.len() as u32 / 2;
    for run in &mut list.runs {
        run.place.group = run.place.group.map(|of| of + count);
    }
    list
}

/// A plane drawn in tiles is the one that is drawn at once.
#[test]
fn tiles_are_parts_of_a_plane() {
    are_parts(&planes());
    are_parts(&faded());
}

fn are_parts(list: &List) {
    let picture = Picture::new(list, WHOLE);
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
