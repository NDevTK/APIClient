//! Draws the scenes of `scenes.txt` and compares them with the pixels that `chrome.mjs` read back of Chrome's canvas.

mod scene;

use raster::filter::{Backdrop, Coloring, Effect, Filter, Filters, Mix, Step};
use raster::list::{Group, Item, List, Paint, Picture, Place, Shape};
use raster::mode::Mode;
use raster::path::{Area, Rect};
use raster::{Pixel, Tile};
use std::fmt::Write;
use std::path::Path;

fn whole(text: &str) -> (Area, Vec<Pixel>) {
    let (area, list) = scene::read(text);
    let mut tile = Tile::new(area);
    Picture::new(&list, area).draw(&mut tile);
    (area, tile.take())
}

/// The colour as `getImageData` gives it, without its alpha.
fn read_back([r, g, b, a]: Pixel) -> Pixel {
    const PART: f32 = 1.0 / 255.0;
    let by = if a == 0 {
        0.0
    } else {
        1.0 / (f32::from(a) * PART)
    };
    let of = |v: u8| (f32::from(v) * PART * by).clamp(0.0, 1.0) * 255.0;
    let [r, g, b] = [r, g, b].map(|v| of(v).round_ties_even() as u8);
    [r, g, b, a]
}

/// The colours with how often each comes, as `chrome.mjs` writes them.
fn written(pixels: &[Pixel]) -> String {
    let mut out = String::new();
    for run in pixels.chunk_by(|a, b| a == b) {
        let [r, g, b, a] = run[0];
        let _ = write!(out, "{r:02x}{g:02x}{b:02x}{a:02x}");
        if run.len() > 1 {
            let _ = write!(out, "*{}", run.len());
        }
        out.push(' ');
    }
    out.trim_end().to_string()
}

fn pixels_of(text: &str) -> Vec<Pixel> {
    let runs = text.split(' ').flat_map(|run| {
        let (color, count) = run.split_once('*').unwrap_or((run, "1"));
        let color = u32::from_str_radix(color, 16).expect("a colour");
        std::iter::repeat_n(color.to_be_bytes(), count.parse().expect("a count"))
    });
    runs.collect()
}

fn read(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join(name);
    std::fs::read_to_string(path).expect("a file of tests")
}

fn scenes() -> Vec<String> {
    let all = read("scenes.txt");
    let lines = all.lines().filter(|line| line.starts_with("size"));
    lines.map(str::to_string).collect()
}

/// With SCENES the scenes of that file are written as Chrome's are, and nothing is compared.
#[test]
fn pixels_are_those_of_chrome() {
    if let Ok(from) = std::env::var("SCENES") {
        let all = std::fs::read_to_string(&from).expect("scenes");
        let out: Vec<String> = all
            .lines()
            .map(|line| written(&whole(line).1.into_iter().map(read_back).collect::<Vec<_>>()))
            .collect();
        return std::fs::write(from + ".ours", out.join("\n") + "\n").expect("room");
    }
    let expected = read("scenes.chrome.txt");
    let expected: Vec<&str> = expected.lines().skip(1).collect();
    let scenes = scenes();
    assert_eq!(expected.len(), scenes.len(), "run chrome.mjs");
    for (text, expected) in scenes.iter().zip(expected) {
        let (area, ours) = whole(text);
        for (i, (own, other)) in ours.iter().zip(pixels_of(expected)).enumerate() {
            let place = (i as i32 % area.right, i as i32 / area.right);
            assert_eq!(read_back(*own), other, "at {place:?} of {text}");
        }
    }
}

/// Draws a picture in tiles of this size and expects what is drawn at once.
fn draw_in_tiles(list: &List, area: Area, size: i32, text: &str) {
    let picture = Picture::new(list, area);
    let mut all = Tile::new(area);
    picture.draw(&mut all);
    for top in (0..area.bottom).step_by(size as usize) {
        for left in (0..area.right).step_by(size as usize) {
            let part = Area {
                left,
                top,
                right: left + size,
                bottom: top + size,
            };
            let part = part.meet(area);
            let mut tile = Tile::new(picture.drawn_for(&(0..list.runs.len()), part));
            picture.draw(&mut tile);
            let tile = tile.part(part);
            for (y, row) in (part.top..).zip(tile.pixels.chunks(part.width() as usize)) {
                let from = (y * area.right + left) as usize;
                let expected = &all.pixels[from..from + row.len()];
                assert_eq!(row, expected, "at {left} {y} of {text}");
            }
        }
    }
}

/// A picture drawn in tiles of any size is the one that is drawn at once.
#[test]
fn tiles_are_parts_of_the_picture() {
    for text in scenes() {
        let (area, list) = scene::read(&text);
        for size in [7, 32] {
            draw_in_tiles(&list, area, size, &text);
        }
    }
}

/// One of each effect, with a use of what is drawn, of nothing, of one step twice and of one within another area.
fn of_element() -> Filter {
    let within = |left, top, right, bottom| Some(Rect::new(left, top, right, bottom));
    let step = |effect, from: &[Option<u32>], within| Step {
        effect,
        from: from.to_vec(),
        within,
    };
    let steps = [
        step(Effect::Colors(Coloring::ToLinear), &[None], None),
        step(
            Effect::Blur([3.0, 0.4]),
            &[Some(0)],
            within(4.0, 6.0, 40.0, 44.0),
        ),
        step(
            Effect::Offset([5.0, -3.0]),
            &[Some(1)],
            within(9.5, 0.0, 60.0, 30.0),
        ),
        step(
            Effect::Flood([0.1, 0.4, 0.8, 0.4]),
            &[],
            within(30.0, 20.0, 70.0, 60.0),
        ),
        step(
            Effect::Tile(Rect::new(6.0, 8.0, 19.0, 21.0)),
            &[Some(1)],
            within(2.0, 2.0, 50.0, 50.0),
        ),
        step(Effect::Spread(true, [2.0, 1.0]), &[Some(4)], None),
        step(
            Effect::Mix(Mix::Mode(Mode::SrcAtop)),
            &[Some(3), Some(5)],
            None,
        ),
        step(
            Effect::Mix(Mix::Sum([0.2, 0.5, 0.4, 0.05])),
            &[Some(6), Some(2)],
            within(1.0, 1.0, 63.0, 61.0),
        ),
        step(Effect::Spread(false, [1.0, 3.0]), &[Some(7)], None),
        step(
            Effect::Shadow([4.0, 4.0], [1.0, 2.0], [0.0, 0.2, 0.0, 0.5]),
            &[Some(8)],
            None,
        ),
        step(
            Effect::Merge,
            &[Some(9), Some(3), None],
            within(0.0, 0.0, 64.0, 58.0),
        ),
        step(Effect::Colors(Coloring::ToSrgb), &[Some(10)], None),
    ];
    Filter::Element(steps.into())
}

/// So it is where what is beside a tile shows in it.
#[test]
fn tiles_of_what_is_filtered_are_parts_of_the_picture() {
    let steps = vec![
        Filter::Blur(1.7),
        Filter::Shadow([9.0, -5.0], 3.0, [200, 0, 90, 180]),
        Filter::Colors([
            [0.2, 0.7, 0.1, 0.0, 0.0],
            [0.0, -1.0, 0.0, 0.0, 1.0],
            [0.0, 0.0, 0.5, 0.0, 0.25],
            [0.0, 0.0, 0.0, 0.8, 0.0],
        ]),
        Filter::Blur(2.5),
    ];
    for text in scenes().iter().step_by(9) {
        let (area, mut list) = scene::read(text);
        if !list.groups.is_empty() {
            continue;
        }
        for steps in [
            steps.clone(),
            steps[..2].to_vec(),
            vec![Filter::Blur(1.2), of_element()],
        ] {
            let group = Group {
                parent: list.groups.len().checked_sub(1).map(|at| at as u32),
                opacity: 0.9,
                begins_below: false,
                mode: Mode::SrcOver,
                clip: None,
                is_light: false,
                filters: Some(Box::new(Filters {
                    transform: None,
                    steps,
                })),
                backdrop: None,
            };
            list.groups.push(group);
        }
        list.change(|place, _| place.group = Some(1));
        draw_in_tiles(&list, area, 11, text);
    }
}

/// So it is where what is below a tile is seen through filters, twice.
#[test]
fn tiles_of_backdrops_are_parts_of_the_picture() {
    let group = |parent, filters: Vec<Filter>, [left, top, right, bottom]: [f32; 4]| Group {
        parent,
        opacity: 0.8,
        begins_below: false,
        mode: Mode::SrcOver,
        clip: None,
        is_light: false,
        filters: None,
        backdrop: Some(Box::new(Backdrop {
            filters: Filters {
                transform: None,
                steps: filters,
            },
            shape: Shape::Rect(Rect::new(left, top, right, bottom)),
        })),
    };
    for text in scenes().iter().step_by(9) {
        let (area, mut list) = scene::read(text);
        if !list.groups.is_empty() {
            continue;
        }
        let shadow = Filter::Shadow([3.0, -2.0], 1.0, [200, 0, 90, 180]);
        list.groups.extend([
            group(None, vec![Filter::Blur(2.2)], [3.0, 4.0, 40.5, 30.0]),
            group(
                None,
                vec![Filter::Blur(5.0), shadow],
                [20.0, -9.0, 33.0, 90.0],
            ),
        ]);
        for (at, rect) in [(0, [3.0, 4.0, 40.5, 30.0]), (1, [20.0, -9.0, 33.0, 90.0])] {
            let [left, top, right, bottom] = rect;
            list.put(
                Place {
                    group: Some(at),
                    ..Place::default()
                },
                Item {
                    shape: Shape::Rect(Rect::new(left, top, right, bottom)),
                    paint: Paint::Color([10, 200, 30, 40]),
                    mode: Mode::SrcOver,
                },
            );
        }
        draw_in_tiles(&list, area, 11, text);
    }
}

/// Far down in a picture that is longer than Skia's numbers reach, shapes are drawn as they are at its top, and one that goes on
/// from square to square has no seam.
#[test]
fn a_long_picture_is_drawn_as_a_short_one() {
    let shape = "path nonzero M 5.3 7.1 C 60 20 -10 30 33.4 41.7 L 12.2 45 Z ;";
    let draw = |map: &str, shape: &str, height: i32, top: i32| {
        let text = format!("size 40 {height} map 1 0 0 1 0 {map} color 10 90 200 180 {shape}");
        let (area, list) = scene::read(&text);
        let mut tile = Tile::new(Area {
            top,
            bottom: top + 50,
            ..area
        });
        Picture::new(&list, area).draw(&mut tile);
        tile.take()
    };
    let below = 3 << 14;
    assert_eq!(
        draw("0", shape, 50, 0),
        draw(&below.to_string(), shape, 80_000, below)
    );
    let band = draw("0", "rect 4.5 100 30 70000", 80_000, below - 25);
    let rows: Vec<&[Pixel]> = band.chunks(40).collect();
    assert!(rows.iter().all(|row| *row == rows[0]) && rows[0][20][3] == 180);
}
