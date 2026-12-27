//! Draws the scenes of `scenes.txt` and compares them with the pixels that `chrome.mjs` read back of Chrome's canvas.

mod scene;

use raster::list::Picture;
use raster::path::Area;
use raster::{Pixel, Tile};
use std::fmt::Write;
use std::path::Path;

fn whole(text: &str) -> (Area, Vec<Pixel>) {
    let (area, list) = scene::read(text);
    let mut tile = Tile::new(area);
    Picture::new(&list, area).draw(&mut tile);
    (area, tile.pixels)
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

/// A picture drawn in tiles of any size is the one that is drawn at once.
#[test]
fn tiles_are_parts_of_the_picture() {
    for text in scenes() {
        let (area, list) = scene::read(&text);
        let picture = Picture::new(&list, area);
        let (_, all) = whole(&text);
        for size in [7, 32] {
            for top in (0..area.bottom).step_by(size as usize) {
                for left in (0..area.right).step_by(size as usize) {
                    let part = Area {
                        left,
                        top,
                        right: left + size,
                        bottom: top + size,
                    };
                    let part = part.meet(area);
                    let mut tile = Tile::new(part);
                    picture.draw(&mut tile);
                    for (y, row) in (part.top..).zip(tile.pixels.chunks(part.width() as usize)) {
                        let from = (y * area.right + left) as usize;
                        assert_eq!(row, &all[from..from + row.len()], "at {left} {y} of {text}");
                    }
                }
            }
        }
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
        tile.pixels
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
