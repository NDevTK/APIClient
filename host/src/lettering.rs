//! What the host's own UI is drawn with: shapes and text laid on a list that `raster/` draws, in two faces that the product ships, since the
//! host reads no font of the machine (docs/spec/host.md).
//!
//! A character that both faces lack is a hollow box, and none is joined with the next or put in an order. What a page wrote is asked about
//! first (`draws`), and is drawn by a renderer where it needs more (own_text.rs).

use std::sync::{Arc, OnceLock};

use fonts::{Drawing, Face, Piece};
use raster::image::Pixels;
use raster::list::{self, Item, List, Paint, Picture, Place, Shape};
use raster::matrix::Matrix;
use raster::mode::Mode;
use raster::path::{Area, Path, Point, Radii, Rect, Rule, Step};
use raster::stroke::{Cap, Join, Pen};
use raster::tiled::Tiled;

/// A face and a size in window pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Type {
    pub is_code: bool,
    pub size: f32,
}

/// What a text of the host's own is in.
pub fn plain(size: f32) -> Type {
    Type {
        is_code: false,
        size,
    }
}

/// The faces: one for words, and one whose characters are all as wide.
fn faces() -> &'static [Face; 2] {
    static FACES: OnceLock<[Face; 2]> = OnceLock::new();
    FACES.get_or_init(|| {
        let own: [&[u8]; 2] = [
            include_bytes!("lettering/liberation_sans.ttf"),
            include_bytes!("lettering/dejavu_sans_mono.ttf"),
        ];
        own.map(|own| Face::read(own.into(), 0).expect("the product's own font"))
    })
}

/// Whether a text is drawn here as it should be: both faces together have its characters, each stands by itself, and it goes from the left.
pub fn draws(text: &str) -> bool {
    let own = plain(1.0);
    text.chars().all(|c| {
        let is_joined = unicode::normal::class(c.into()) != 0;
        !is_joined && unicode::bidi::strong(c.into()) != Some(true) && own.find(c).is_some()
    })
}

impl Type {
    /// The face that has a character, its glyph there, and how far it takes the text.
    fn find(self, c: char) -> Option<(&'static Face, u16, f32)> {
        let [words, code] = faces();
        let order = if self.is_code {
            [code, words]
        } else {
            [words, code]
        };
        let of = |face: &'static Face| Some((face, face.glyph(c)?));
        let (face, glyph) = order.into_iter().find_map(of)?;
        let advance = face.advance(glyph) * self.size / face.metrics().units_per_em;
        Some((face, glyph, advance))
    }

    fn advance(self, c: char) -> f32 {
        self.find(c).map_or(self.size, |(.., advance)| advance)
    }

    pub fn width(self, text: &str) -> f32 {
        text.chars().map(|c| self.advance(c)).sum()
    }

    /// Where the baseline is of a line whose letters stand in the middle between two heights.
    pub fn baseline(self, top: f32, bottom: f32) -> f32 {
        let mut capital = Path::new();
        letter(&mut capital, self, [0.0; 2], 'H', 0.0);
        let area = capital.bounds().expect("both faces have it");
        ((top + bottom - area.top - area.bottom) / 2.0).round()
    }

    /// As much of a text as there is room for, with a sign of what is left out.
    pub fn cut(self, text: &str, room: f32) -> String {
        const MORE: char = '\u{2026}';
        if self.width(text) <= room {
            return text.to_owned();
        }
        let (mut cut, mut at) = (String::new(), self.advance(MORE));
        for c in text.chars() {
            at += self.advance(c);
            if at > room {
                break;
            }
            cut.push(c);
        }
        cut.push(MORE);
        cut
    }

    /// The lines of a text in this width, which are parted at spaces.
    pub fn lines(self, text: &str, room: f32) -> Vec<String> {
        let mut lines = vec![String::new()];
        for word in text.split(' ') {
            let line = lines.last_mut().expect("there is one");
            if line.is_empty() {
                line.push_str(word);
            } else if self.width(line) + self.width(" ") + self.width(word) <= room {
                line.push(' ');
                line.push_str(word);
            } else {
                lines.push(word.to_owned());
            }
        }
        lines
    }
}

/// The type whose characters stand in cells, and a cell's width and height, in window pixels.
pub fn code(scale: f64) -> (Type, u32, u32) {
    let side = |logical: f64| ((logical * scale).round() as u32).max(1);
    let (width, height) = (side(8.0), side(19.0));
    let one = Type {
        is_code: true,
        size: 1.0,
    };
    let size = width as f32 / one.advance('0');
    (Type { size, ..one }, width, height)
}

/// A colour of the browser's own as 0x00RRGGBB: in a light system and in a dark one.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Color(pub u32, pub u32);

impl Color {
    /// The same in both.
    pub const fn one(color: u32) -> Color {
        Color(color, color)
    }

    pub const fn seen(self, is_dark: bool) -> u32 {
        if is_dark { self.1 } else { self.0 }
    }
}

fn pixel(color: u32) -> [u8; 4] {
    let [_, r, g, b] = color.to_be_bytes();
    [r, g, b, 255]
}

/// Shapes and texts, the last one uppermost.
#[derive(Default)]
pub struct Sheet {
    list: List,
    clip: Option<u32>,
    /// Which one of each colour is seen on it.
    is_dark: bool,
}

impl Sheet {
    pub fn of(is_dark: bool) -> Sheet {
        Sheet {
            is_dark,
            ..Sheet::default()
        }
    }

    pub fn seen(&self, color: Color) -> u32 {
        color.seen(self.is_dark)
    }

    fn color(&self, color: Color) -> [u8; 4] {
        pixel(self.seen(color))
    }

    fn put(&mut self, shape: Shape, paint: Paint) {
        self.put_as(shape, paint, Mode::SrcOver);
    }

    fn put_as(&mut self, shape: Shape, paint: Paint, mode: Mode) {
        self.list.put(
            Place {
                clip: self.clip,
                ..Place::default()
            },
            Item { shape, paint, mode },
        );
    }

    /// Nothing that is put from here on is seen beyond this, or anything is.
    pub fn keep_in(&mut self, area: Option<Rect>) {
        self.clip = area.map(|area| {
            self.list.clips.push(list::Clip {
                parent: None,
                transform: None,
                shape: Shape::Rect(area),
            });
            self.list.clips.len() as u32 - 1
        });
    }

    pub fn fill(&mut self, area: Rect, color: Color) {
        self.put(Shape::Rect(area), Paint::Color(self.color(color)));
    }

    /// An area whose corners are round.
    pub fn fill_round(&mut self, area: Rect, [upper, lower]: [f32; 2], color: Color) {
        let path = rounded(area, [upper, upper, lower, lower]);
        self.put(
            Shape::Path(path, Rule::NonZero),
            Paint::Color(self.color(color)),
        );
    }

    /// The same with a radius for each corner, clockwise from the upper left one.
    pub fn fill_corners(&mut self, area: Rect, radii: [f32; 4], color: Color) {
        let shape = Shape::Path(rounded(area, radii), Rule::NonZero);
        self.put(shape, Paint::Color(self.color(color)));
    }

    /// Such an area in a black so dense, of 255.
    pub fn shade(&mut self, area: Rect, radii: [f32; 4], alpha: u8) {
        let shape = Shape::Path(rounded(area, radii), Rule::NonZero);
        self.put(shape, Paint::Color([0, 0, 0, alpha]));
    }

    pub fn fill_path(&mut self, path: Path, color: Color) {
        self.put(
            Shape::Path(path, Rule::NonZero),
            Paint::Color(self.color(color)),
        );
    }

    /// A line inside of the edge of such an area.
    pub fn frame_round(&mut self, area: Rect, radius: f32, width: f32, color: Color) {
        let half = width / 2.0;
        let area = Rect {
            left: area.left + half,
            top: area.top + half,
            right: area.right - half,
            bottom: area.bottom - half,
        };
        self.line(rounded(area, [radius - half; 4]), width, color);
    }

    pub fn line(&mut self, path: Path, width: f32, color: Color) {
        let pen = Pen {
            width,
            cap: Cap::Round,
            join: Join::Round,
            limit: 4.0,
        };
        self.put(Shape::Line(path, pen), Paint::Color(self.color(color)));
    }

    /// A text from a place on its baseline. Where it ends.
    pub fn text(&mut self, of: Type, [left, baseline]: [f32; 2], text: &str, color: Color) -> f32 {
        let (mut path, mut x) = (Path::new(), left);
        for c in text.chars() {
            let advance = of.advance(c);
            letter(&mut path, of, [x, baseline], c, advance);
            x += advance;
        }
        self.lettering(path, color);
        x
    }

    /// A picture of a text from this pixel on. On white it is multiplied onto what is below it, and on black, as a dark sheet has it, it is screened
    /// onto that.
    pub fn picture(&mut self, image: &Arc<Pixels>, [left, top]: [f32; 2]) {
        let [width, height] = image.size.map(|side| side as f32);
        if image.pixels.is_empty() {
            return;
        }
        let shape = Shape::Rect(Rect {
            left,
            top,
            right: left + width,
            bottom: top + height,
        });
        let paint = Paint::Tiled(Box::new(Tiled {
            image: image.clone(),
            repeats: [false; 2],
            matrix: Matrix::shift(left, top),
            is_smooth: false,
            alpha: 255,
        }));
        let mode = match self.is_dark {
            true => Mode::Screen,
            false => Mode::Multiply,
        };
        self.put_as(shape, paint, mode);
    }

    /// The same with each character in a cell of its own.
    pub fn cells(
        &mut self,
        of: Type,
        [left, baseline]: [f32; 2],
        cell: u32,
        text: &str,
        color: Color,
    ) {
        let mut path = Path::new();
        for (c, at) in text.chars().zip(0u32..) {
            let place = [left + (at * cell) as f32, baseline];
            letter(&mut path, of, place, c, cell as f32);
        }
        self.lettering(path, color);
    }

    fn lettering(&mut self, path: Path, color: Color) {
        if path.bounds().is_some() {
            self.put(
                Shape::Path(path, Rule::NonZero),
                Paint::Text(self.color(color)),
            );
        }
    }

    /// Draws it over an area of a window's pixels, `width` to a row.
    pub fn draw(&self, target: &mut [u32], width: u32, area: Area) {
        let side = |v: u32| i32::try_from(v).expect("a window's side");
        let whole = Area {
            left: 0,
            top: 0,
            right: side(width),
            bottom: side(target.len() as u32 / width.max(1)),
        };
        let area = area.meet(whole);
        if area.is_empty() {
            return;
        }
        let mut tile = raster::Tile::new(area);
        let across = area.width() as usize;
        let start = |y: usize| (area.top as usize + y) * width as usize + area.left as usize;
        for (y, row) in tile.pixels.chunks_exact_mut(across).enumerate() {
            for (to, from) in row.iter_mut().zip(&target[start(y)..]) {
                *to = pixel(*from);
            }
        }
        Picture::new(&self.list, whole).draw(&mut tile);
        for (y, row) in tile.pixels.chunks_exact(across).enumerate() {
            for (to, [r, g, b, _]) in target[start(y)..].iter_mut().zip(row) {
                *to = u32::from_be_bytes([0, *r, *g, *b]);
            }
        }
    }
}

/// The outline of an area whose corners are round, from the upper left one on as the clock goes.
fn rounded(area: Rect, radii: [f32; 4]) -> Path {
    let radii: Radii = radii.map(|radius| [radius.max(0.0); 2]);
    let mut path = Path::new();
    path.add_rounded(area, radii);
    path
}

/// Adds a character at a place, or a hollow box so wide where no face has it.
fn letter(path: &mut Path, of: Type, [x, y]: [f32; 2], c: char, advance: f32) {
    let to = |[across, down]: [f32; 2]| Point::new(x + across, y + down);
    let Some((face, glyph, _)) = of.find(c) else {
        let (edge, high) = (of.size / 13.0, of.size * 0.72);
        path.add_rect(Rect {
            left: x + edge,
            top: y - high,
            right: x + advance - edge,
            bottom: y,
        });
        // The other way around, so that nothing is within.
        path.move_to(to([2.0 * edge, edge - high]));
        path.line_to(to([2.0 * edge, -edge]));
        path.line_to(to([advance - 2.0 * edge, -edge]));
        path.line_to(to([advance - 2.0 * edge, edge - high]));
        path.close();
        return;
    };
    let Drawing::Outline(pieces) = face.drawing(glyph, of.size) else {
        return;
    };
    for piece in pieces.iter() {
        match *piece {
            Piece::Move(at) => path.move_to(to(at)),
            Piece::Line(at) => path.line_to(to(at)),
            Piece::Quad(at) => path.go(Step::Quadratic(at.map(to))),
            Piece::Cubic(at) => path.go(Step::Cubic(at.map(to))),
            Piece::Close => path.close(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A character in a cell stays in it, one that no face has is a box, and nothing is drawn beyond the area.
    #[test]
    fn letters_stand_where_they_are_put() {
        let (own, cell, line) = code(1.0);
        assert_eq!((cell, line), (8, 19));
        let mut sheet = Sheet::default();
        sheet.cells(own, [8.0, 14.0], cell, "W\u{4E2D}", Color::one(0));
        let mut target = vec![0x00ff_ffff; 60 * 19];
        let area = Area {
            left: 0,
            top: 0,
            right: 24,
            bottom: 19,
        };
        sheet.draw(&mut target, 60, area);
        let inked = |column: usize| (0..19).any(|y| target[y * 60 + column] != 0x00ff_ffff);
        assert!(!inked(7) && inked(8) && inked(17));
        assert!((24..60).all(|column| !inked(column)));
    }

    #[test]
    fn what_needs_more_than_its_faces_is_known() {
        for own in ["", "a \u{2013} caf\u{e9}", "\u{416}", "\u{3a9} 1"] {
            assert!(draws(own), "{own}");
        }
        for other in [
            "\u{4e2d}",
            "e\u{301}",
            "a \u{645}",
            "\u{5d0}",
            "\u{915}",
            "\u{1f600}",
        ] {
            assert!(!draws(other), "{other}");
        }
    }

    #[test]
    fn a_text_is_cut_and_parted_by_its_width() {
        let own = plain(14.0);
        let text = "a page of its own";
        let room = own.width("a page of");
        assert_eq!(own.lines(text, room), ["a page of", "its own"]);
        let cut = own.cut(text, room);
        assert!(cut.ends_with('\u{2026}') && own.width(&cut) <= room);
        assert_eq!(own.cut("a", room), "a");
    }
}
