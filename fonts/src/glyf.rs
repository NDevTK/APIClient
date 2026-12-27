//! Outlines of TrueType: OpenType 1.9.1 `glyf` and `loca`, with the changes of `gvar`. The points are scaled as FreeType scales them
//! without hinting, and skrifa 0.49 after it, in 1/64 of a pixel: what Chrome 159 paints.
//!
//! Residual. Not covered: the instructions of a font that draws nothing right without them (skrifa's `is_hint_reliant`). The next diff
//! runs them for such a font. Absence shows as: characters of the old MingLiU whose strokes stand apart.

use crate::drawing::{Drawing, Pen};
use crate::fixed::{ONE, over, times, whole as round};
use crate::table::{Bytes, Tables};
use crate::variations::{Coords, Glyphs};

/// Skrifa's limits: a glyph past them is not painted.
const DEPTH: usize = 64;
const PARTS: usize = 2048;
const POINTS: usize = 1 << 16;

type Point = [i32; 2];

/// Of the flags of a point, and of a part.
const ON_CURVE: u8 = 1;
const CUBIC: u8 = 0x80;
const WORDS: u16 = 1;
const OFFSETS: u16 = 2;
const SCALE: u16 = 8;
const MORE: u16 = 0x20;
const TWO_SCALES: u16 = 0x40;
const MATRIX: u16 = 0x80;
const OWN_METRICS: u16 = 0x200;
const SCALED_OFFSET: u16 = 0x800;
const UNSCALED_OFFSET: u16 = 0x1000;

/// A part of a composite glyph.
struct Part {
    flags: u16,
    glyph: u16,
    /// An offset, or the numbers of two points.
    place: Point,
    /// xx, yx, xy and yy.
    matrix: [i32; 4],
}

/// A composite glyph whose parts are being read.
struct Whole<'a> {
    glyph: u16,
    parts: Bytes<'a>,
    count: usize,
    has_more: bool,
    /// What its parts move by.
    moves: Option<Vec<Point>>,
    /// Its first point, and its origin where no part gives its own.
    base: usize,
    origin: i32,
    /// The part that is being read, and its first point.
    part: Option<(Part, usize)>,
}

struct Loader<'a> {
    tables: &'a Tables,
    glyphs: Option<Glyphs<'a>>,
    scale: i32,
    points: Vec<Point>,
    flags: Vec<u8>,
    ends: Vec<usize>,
}

/// What a font paints for a glyph at a size.
pub fn draw(tables: &Tables, coords: &Coords, units: u16, glyph: u16, size: f32) -> Drawing {
    let mut loader = Loader {
        tables,
        glyphs: Glyphs::new(tables, coords),
        scale: over((size * 64.0) as i32, units.into()),
        points: Vec::new(),
        flags: Vec::new(),
        ends: Vec::new(),
    };
    let drawn = loader.load(glyph).and_then(|origin| {
        for point in &mut loader.points {
            point[0] = point[0].wrapping_sub(origin);
        }
        loader.path()
    });
    drawn.unwrap_or(Drawing::Nothing)
}

impl<'a> Loader<'a> {
    /// The bytes of a glyph, none of which one without an outline has, or nothing where there is no such glyph.
    fn bytes(&self, glyph: u16) -> Option<Bytes<'a>> {
        let (loca, glyf) = (self.tables.get(b"loca"), self.tables.get(b"glyf"));
        let at = |i: usize| match self.tables.get(b"head").u16(50)? {
            0 => loca.u16(2 * i).map(|at| 2 * usize::from(at)),
            _ => loca.u32(4 * i).map(|at| at as usize),
        };
        let (from, to) = (at(glyph.into())?, at(usize::from(glyph) + 1)?);
        match from == to {
            true => Some(Bytes::default()),
            false => glyf.0.get(from..to).map(Bytes),
        }
    }

    /// Where the first phantom point stands, from which a glyph is painted: its left edge less its left side bearing.
    fn origin(&self, glyph: u16, bytes: Bytes<'_>) -> i32 {
        let widths = usize::from(self.tables.get(b"hhea").u16(34).unwrap_or(0));
        let (hmtx, glyph) = (self.tables.get(b"hmtx"), usize::from(glyph));
        let bearing = match glyph < widths {
            true => hmtx.i16(4 * glyph + 2),
            false => hmtx.i16(4 * widths + 2 * (glyph - widths)),
        };
        i32::from(bytes.i16(2).unwrap_or(0)) - i32::from(bearing.unwrap_or(0))
    }

    /// Reads a glyph and all that it is made of, and says from where it is painted. Nothing where it does not hold together.
    fn load(&mut self, glyph: u16) -> Option<i32> {
        let mut open: Vec<Whole<'a>> = Vec::new();
        let (mut next, mut parts) = (glyph, 0);
        loop {
            let bytes = self.bytes(next)?;
            let mut origin = self.origin(next, bytes);
            match bytes.i16(0) {
                None if !bytes.is_empty() => return None,
                None => {
                    let points = [[origin, 0], [0; 2], [0; 2], [0; 2]];
                    let glyphs = self.glyphs.as_ref();
                    let moves = glyphs.and_then(|glyphs| glyphs.of_points(next, &points, &[]));
                    let by = moves.map_or(0, |moves| round(moves[0][0]));
                    origin = times(origin.wrapping_add(by), self.scale);
                }
                Some(contours @ 0..) => {
                    origin = self.simple(next, bytes, contours.unsigned_abs().into(), origin)?;
                }
                Some(_) => open.push(self.composite(next, bytes, origin)?),
            }
            // The part that has just been read has its place, until one has another behind it.
            next = loop {
                let Some(whole) = open.last_mut() else {
                    return Some(origin);
                };
                if let Some((part, from)) = whole.part.take() {
                    if part.flags & OWN_METRICS != 0 {
                        whole.origin = origin;
                    }
                    let moved = whole.moves.as_ref().map(|moves| moves[whole.count - 1]);
                    let base = whole.base;
                    self.put(&part, base, from, moved)?;
                }
                let whole = open.last_mut().expect("it is there still");
                match whole.next() {
                    Some(part) => {
                        parts += 1;
                        (parts <= PARTS && open.len() <= DEPTH).then_some(())?;
                        let glyph = part.glyph;
                        let whole = open.last_mut().expect("it is there still");
                        whole.part = Some((part, self.points.len()));
                        break glyph;
                    }
                    None => origin = open.pop().expect("it is there still").origin,
                }
            };
        }
    }

    /// "Simple glyph description", whose points are put behind those that are there.
    fn simple(
        &mut self,
        glyph: u16,
        bytes: Bytes<'_>,
        contours: usize,
        origin: i32,
    ) -> Option<i32> {
        let from = self.points.len();
        let mut ends = Vec::with_capacity(contours);
        for i in 0..contours {
            let end = usize::from(bytes.u16(10 + 2 * i)?);
            (ends.last().is_none_or(|last| *last <= end)).then_some(())?;
            ends.push(end);
        }
        let count = ends.last().map_or(0, |end| end + 1);
        (from + count <= POINTS).then_some(())?;
        let mut at = 10 + 2 * contours;
        at += 2 + usize::from(bytes.u16(at)?);
        let (mut points, flags) = coordinates(bytes, at, count)?;
        points.extend([[origin, 0], [0; 2], [0; 2], [0; 2]]);
        let moves = self.glyphs.as_ref();
        let moves = moves.and_then(|glyphs| glyphs.of_points(glyph, &points, &ends));
        let scale = self.scale;
        let scaled: Vec<Point> = match &moves {
            None => points.iter().map(|p| p.map(|v| times(v, scale))).collect(),
            Some(moves) => {
                // A change is taken in 1/64 of a font unit, but where the font has `HVAR` in whole ones for the origin.
                let has_widths = !self.tables.get(b"HVAR").is_empty();
                let one = |i: usize, axis: usize| {
                    let by = moves[i][axis];
                    let by = match i == count && has_widths {
                        true => round(by) << 6,
                        false => by.wrapping_add(0x200) >> 10,
                    };
                    let v = points[i][axis].wrapping_shl(6).wrapping_add(by);
                    times(v, scale).wrapping_add(32) >> 6
                };
                (0..=count).map(|i| [one(i, 0), one(i, 1)]).collect()
            }
        };
        self.points.extend(&scaled[..count]);
        self.flags.extend(flags);
        self.ends.extend(ends.iter().map(|end| end + from));
        Some(scaled[count][0])
    }

    /// "Composite glyph description", of which no part is read yet.
    fn composite(&self, glyph: u16, bytes: Bytes<'a>, mut origin: i32) -> Option<Whole<'a>> {
        let mut whole = Whole {
            glyph,
            parts: bytes.from(10)?,
            count: 0,
            has_more: true,
            moves: None,
            base: self.points.len(),
            origin,
            part: None,
        };
        if let Some(glyphs) = &self.glyphs {
            let start = whole.parts;
            while whole.next().is_some() {}
            whole.moves = glyphs.of_parts(whole.glyph, whole.count);
            if let Some(moves) = &whole.moves {
                origin = origin.wrapping_add(round(moves[whole.count][0]));
            }
            (whole.parts, whole.count, whole.has_more) = (start, 0, true);
        }
        whole.origin = times(origin, self.scale);
        Some(whole)
    }

    /// Puts a part in its place: its points are those from `from` on, and those of the glyph it is a part of begin at `base`.
    fn put(&mut self, part: &Part, base: usize, from: usize, moved: Option<Point>) -> Option<()> {
        let [xx, yx, xy, yy] = part.matrix;
        let has_matrix = part.flags & (SCALE | TWO_SCALES | MATRIX) != 0;
        if has_matrix {
            for point in &mut self.points[from..] {
                let [x, y] = *point;
                *point = [
                    times(x, xx).wrapping_add(times(y, xy)),
                    times(x, yx).wrapping_add(times(y, yy)),
                ];
            }
        }
        let by = if part.flags & OFFSETS == 0 {
            let of = part.place.map(|i| i as usize);
            let (to, own) = (
                self.points.get(base + of[0])?,
                self.points.get(from + of[1])?,
            );
            [to[0].wrapping_sub(own[0]), to[1].wrapping_sub(own[1])]
        } else {
            let mut place = part.place;
            if has_matrix && part.flags & (SCALED_OFFSET | UNSCALED_OFFSET) == SCALED_OFFSET {
                // The length of an arm of the matrix as FreeType guesses it.
                let length = |a: i32, b: i32| {
                    let (a, b) = (a.abs(), b.abs());
                    a.max(b) + ((3 * a.min(b)) >> 3)
                };
                place = [
                    times(place[0], length(xx, xy)),
                    times(place[1], length(yy, yx)),
                ];
            }
            let moved = moved.unwrap_or_default();
            [0, 1].map(|i| times(place[i].wrapping_add(round(moved[i])), self.scale))
        };
        for point in &mut self.points[from..] {
            *point = [point[0].wrapping_add(by[0]), point[1].wrapping_add(by[1])];
        }
        Some(())
    }

    /// The curves of the contours, or nothing where the kinds of their points make none.
    fn path(&self) -> Option<Drawing> {
        let mut pen = Pen::default();
        let mut start = 0;
        for end in self.ends.iter().map(|end| end + 1) {
            // A contour that is empty is none.
            if start < end {
                contour(&self.points[start..end], &self.flags[start..end], &mut pen)?;
            }
            start = end;
        }
        Some(pen.end())
    }
}

impl Whole<'_> {
    /// The next part, none behind the last, and where the bytes end in one.
    fn next(&mut self) -> Option<Part> {
        let bytes = self.has_more.then_some(self.parts)?;
        self.has_more = false;
        let (flags, glyph) = (bytes.u16(0)?, bytes.u16(2)?);
        let (place, mut at) = match (flags & OFFSETS != 0, flags & WORDS != 0) {
            (true, true) => ([bytes.i16(4)?.into(), bytes.i16(6)?.into()], 8),
            (true, false) => {
                let [x, y] = [bytes.u8(4)?, bytes.u8(5)?].map(|v| i32::from(v.cast_signed()));
                ([x, y], 6)
            }
            (false, true) => ([bytes.u16(4)?.into(), bytes.u16(6)?.into()], 8),
            (false, false) => ([bytes.u8(4)?.into(), bytes.u8(5)?.into()], 6),
        };
        let mut read = || {
            let v = bytes.i16(at).map(|v| 4 * i32::from(v));
            at += 2;
            v
        };
        let matrix = if flags & SCALE != 0 {
            let scale = read()?;
            [scale, 0, 0, scale]
        } else if flags & TWO_SCALES != 0 {
            [read()?, 0, 0, read()?]
        } else if flags & MATRIX != 0 {
            [read()?, read()?, read()?, read()?]
        } else {
            [ONE, 0, 0, ONE]
        };
        self.parts = bytes.from(at)?;
        self.has_more = flags & MORE != 0;
        self.count += 1;
        Some(Part {
            flags,
            glyph,
            place,
            matrix,
        })
    }
}

/// The coordinates and flags of `count` points, which stand from `at` on.
fn coordinates(bytes: Bytes<'_>, mut at: usize, count: usize) -> Option<(Vec<Point>, Vec<u8>)> {
    let mut flags = Vec::with_capacity(count);
    while flags.len() < count {
        let flag = bytes.u8(at)?;
        at += 1;
        let mut times = 1;
        if flag & 8 != 0 {
            times += usize::from(bytes.u8(at)?);
            at += 1;
        }
        flags.resize((flags.len() + times).min(count), flag);
    }
    let mut points = vec![[0; 2]; count];
    for (axis, short, same) in [(0, 2, 0x10), (1, 4, 0x20)] {
        let mut v = 0_i32;
        for (point, flag) in points.iter_mut().zip(&flags) {
            let is_same = flag & same != 0;
            let step = if flag & short != 0 {
                let step = i32::from(bytes.u8(at)?);
                at += 1;
                if is_same { step } else { -step }
            } else if is_same {
                0
            } else {
                at += 2;
                bytes.i16(at - 2)?.into()
            };
            v = v.wrapping_add(step);
            point[axis] = v;
        }
    }
    flags.iter_mut().for_each(|flag| *flag &= ON_CURVE | CUBIC);
    Some((points, flags))
}

fn pixels(point: Point) -> [f32; 2] {
    point.map(|v| v as f32 / 64.0)
}

fn between(a: Point, b: Point) -> Point {
    [0, 1].map(|i| a[i].wrapping_add(b[i]) / 2)
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    On,
    Quad,
    Cubic,
}

fn kind(flag: u8) -> Kind {
    match flag {
        _ if flag & ON_CURVE != 0 => Kind::On,
        _ if flag & CUBIC != 0 => Kind::Cubic,
        _ => Kind::Quad,
    }
}

/// The control points that wait for the end of their curve.
enum Held {
    Nothing,
    Quad(Point),
    Cubic(Point),
    Cubics(Point, Point),
}

/// One contour of `glyf`'s "Glyph Headers and Descriptions": between two control points in a row lies a point of the curve, and of
/// cubic ones between each two pairs. Where the first is none of the curve it begins at the last, as with FreeType.
fn contour(points: &[Point], flags: &[u8], pen: &mut Pen) -> Option<()> {
    let count = points.len();
    let (first, last) = (points[0], points[count - 1]);
    let (start, range) = match (kind(flags[0]), kind(flags[count - 1])) {
        (Kind::On, _) => (first, 1..count),
        (_, Kind::On) => (last, 0..count - 1),
        (one, other) if one == other => (between(last, first), 0..count),
        _ => return None,
    };
    pen.go(pixels(start));
    let mut held = Held::Nothing;
    for i in range {
        held = curve(held, points[i], kind(flags[i]), pen)?;
    }
    if !matches!(held, Held::Nothing) {
        curve(held, start, Kind::On, pen)?;
    }
    pen.close();
    Some(())
}

/// Draws what the point ends, and gives what then waits.
fn curve(held: Held, point: Point, kind: Kind, pen: &mut Pen) -> Option<Held> {
    Some(match (held, kind) {
        (Held::Nothing, Kind::On) => {
            pen.line(pixels(point));
            Held::Nothing
        }
        (Held::Nothing, Kind::Quad) => Held::Quad(point),
        (Held::Nothing, Kind::Cubic) => Held::Cubic(point),
        (Held::Quad(control), Kind::On) => {
            pen.quad(pixels(control), pixels(point));
            Held::Nothing
        }
        (Held::Quad(control), Kind::Quad) => {
            pen.quad(pixels(control), pixels(between(control, point)));
            Held::Quad(point)
        }
        (Held::Cubic(control), Kind::Cubic) => Held::Cubics(control, point),
        (Held::Cubics(one, two), Kind::On) => {
            pen.cubic(pixels(one), pixels(two), pixels(point));
            Held::Nothing
        }
        (Held::Cubics(one, two), Kind::Cubic) => {
            pen.cubic(pixels(one), pixels(two), pixels(between(two, point)));
            Held::Cubic(point)
        }
        _ => return None,
    })
}

/// What the width of a glyph changes by at the place where the font has no `HVAR`: that of its phantom points, or of the last part's
/// that gives it its measures.
pub fn width_change(tables: &Tables, coords: &Coords, mut glyph: u16) -> i32 {
    let loader = Loader {
        tables,
        glyphs: Glyphs::new(tables, coords),
        scale: ONE,
        points: Vec::new(),
        flags: Vec::new(),
        ends: Vec::new(),
    };
    let mut find = || {
        let glyphs = loader.glyphs.as_ref()?;
        for _ in 0..=DEPTH {
            let bytes = loader.bytes(glyph)?;
            let contours = bytes.i16(0).unwrap_or(0);
            let mut count = 0;
            if let Some(last) = contours.checked_sub(1).filter(|last| *last >= 0) {
                count = usize::from(bytes.u16(10 + 2 * usize::from(last.unsigned_abs()))?) + 1;
            }
            let mut other = None;
            if contours < 0 {
                let mut whole = loader.composite(glyph, bytes, 0)?;
                while let Some(part) = whole.next() {
                    other = (part.flags & OWN_METRICS != 0)
                        .then_some(part.glyph)
                        .or(other);
                }
                count = whole.count;
            }
            match other {
                Some(other) => glyph = other,
                None => {
                    let moves = glyphs.of_parts(glyph, count)?;
                    return Some(round(moves[count + 1][0].wrapping_sub(moves[count][0])));
                }
            }
        }
        None
    };
    find().unwrap_or(0)
}
