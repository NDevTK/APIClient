//! A shape is drawn alike wherever it stands on a long page.

use raster::Tile;
use raster::list::{Item, List, Paint, Part, Picture, Place, Run, Shape};
use raster::mode::Mode;
use raster::path::{Area, Path, Point, Rule, Step};
use raster::stroke::{Cap, Join, Pen};
use std::sync::Arc;

const PAGE: i32 = 16_384;

/// A box with round corners, a letter's bow, a slanted line and a wave, each of its own kind of edges.
fn shapes(x: f32, y: f32) -> Path {
    let p = |a: f32, b: f32| Point::new(x + a, y + b);
    let mut path = Path::new();
    path.move_to(p(8.0, 4.25));
    path.line_to(p(50.0, 4.25));
    path.go(Step::Quadratic([p(56.0, 4.25), p(56.0, 10.0)]));
    path.line_to(p(56.0, 30.5));
    path.go(Step::Quadratic([p(56.0, 36.0), p(50.0, 36.0)]));
    path.line_to(p(8.0, 36.0));
    path.close();
    path.move_to(p(70.0, 8.0));
    path.line_to(p(90.5, 33.0));
    path.line_to(p(74.25, 33.0));
    path.close();
    path.move_to(p(100.0, 20.0));
    path.go(Step::Cubic([p(104.0, 2.0), p(112.0, 50.0), p(118.0, 9.5)]));
    path.line_to(p(118.0, 36.0));
    path.close();
    path
}

fn drawn(shape: impl Fn(Path) -> Shape, x: i32, y: i32) -> Vec<[u8; 4]> {
    let item = Item {
        shape: shape(shapes(x as f32, y as f32)),
        paint: Paint::Color([0, 0, 0, 255]),
        mode: Mode::SrcOver,
    };
    let place = Place {
        transform: None,
        clip: None,
        group: None,
    };
    let part = Arc::new(Part::from_iter([item]));
    let mut list = List::default();
    list.runs.extend([Run { place, part }]);
    let page = Area {
        left: 0,
        top: 0,
        right: PAGE,
        bottom: PAGE,
    };
    let picture = Picture::new(&list, page);
    let mut tile = Tile::new(Area {
        left: x,
        top: y,
        right: x + 128,
        bottom: y + 40,
    });
    picture.draw(&mut tile);
    tile.take()
}

/// `by`: how far a pixel's alpha may be from that of the first place.
fn is_alike(shape: impl Fn(Path) -> Shape, by: u8) {
    let near = drawn(&shape, 0, 0);
    assert!(near.iter().filter(|pixel| pixel[3] > 0).count() > 400);
    for at in [4000, 8152, 8180, 8192, 12_000, PAGE - 128] {
        for [x, y] in [[0, at], [at, 0]] {
            let far = drawn(&shape, x, y);
            let all = far.iter().zip(&near).map(|(a, b)| a[3].abs_diff(b[3]));
            let most = all.max().expect("it has pixels");
            assert!(most <= by, "{most} at {x}, {y}");
        }
    }
}

#[test]
fn what_is_filled_is_alike_at_each_place() {
    is_alike(|path| Shape::Path(path, Rule::NonZero), 0);
    is_alike(|path| Shape::Sharp(path, Rule::NonZero), 0);
}

#[test]
fn a_line_is_alike_at_each_place() {
    let pen = Pen {
        width: 1.0,
        cap: Cap::Butt,
        join: Join::Miter,
        limit: 4.0,
    };
    // Its curves are cut into lines where they stand, in numbers of 24 bits.
    is_alike(|path| Shape::Line(path, pen), 16);
}
