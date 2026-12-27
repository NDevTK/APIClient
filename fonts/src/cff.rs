//! Outlines of `CFF ` and `CFF2`: Adobe Technical Note #5176 "The Compact Font Format Specification" and OpenType 1.9.1 "CFF2". The
//! points are scaled as skrifa 0.49 scales them without hinting, in 1/64 of a pixel: what Chrome 159 paints.

use crate::charstring::{self, Font, Sink};
use crate::drawing::{Drawing, Pen};
use crate::fixed::{ONE, of, over, times, times_over};
use crate::table::{Bytes, Tables};
use crate::variations::{self, Coords};

/// "INDEX Data": pieces of bytes by their numbers.
#[derive(Clone, Copy, Default)]
struct Index<'a> {
    bytes: Bytes<'a>,
    count: usize,
    /// Of an offset, and where the first stands.
    size: usize,
    offsets: usize,
}

impl<'a> Index<'a> {
    /// The index that the bytes begin with, whose count has 32 bits in CFF2, and how long it is.
    fn read(bytes: Bytes<'a>, is_two: bool) -> Option<(Index<'a>, usize)> {
        let (count, at) = match is_two {
            true => (bytes.u32(0)? as usize, 4),
            false => (bytes.u16(0)?.into(), 2),
        };
        if count == 0 {
            return Some((Index::default(), at));
        }
        let size = usize::from(bytes.u8(at)?);
        (1..=4).contains(&size).then_some(())?;
        let index = Index {
            bytes,
            count,
            size,
            offsets: at + 1,
        };
        let end = index.place(count)?;
        Some((index, end))
    }

    /// Where a piece begins.
    fn place(self, i: usize) -> Option<usize> {
        let at = self.offsets.checked_add(i.checked_mul(self.size)?)?;
        let bytes = self.bytes.0.get(at..at.checked_add(self.size)?)?;
        let offset = bytes.iter().fold(0, |v, byte| v << 8 | usize::from(*byte));
        // The offsets count from the byte before the pieces.
        let base = self.offsets + (self.count + 1) * self.size - 1;
        base.checked_add(offset)
    }

    fn get(self, i: usize) -> Option<Bytes<'a>> {
        (i < self.count).then_some(())?;
        self.bytes
            .0
            .get(self.place(i)?..self.place(i + 1)?)
            .map(Bytes)
    }

    /// The subroutine that a program calls by this number: Technical Note #5177 "Subroutine Operators".
    fn called(self, number: i32) -> Option<Bytes<'a>> {
        let bias = match self.count {
            0..1240 => 107,
            1240..33900 => 1131,
            _ => 32768,
        };
        self.get(usize::try_from(number.checked_add(bias)?).ok()?)
    }
}

/// "FontMatrix" with how many of its units an em has.
#[derive(Clone, Copy, PartialEq)]
struct Matrix {
    /// xx, yx, xy, yy, and what is added.
    all: [i32; 6],
    units: i32,
}

/// What a dictionary says of what is drawn: "DICT Data".
#[derive(Clone, Default)]
struct Dict {
    programs: Option<usize>,
    fonts: Option<usize>,
    select: Option<usize>,
    /// Where the private one begins, and its length.
    private: Option<(usize, usize)>,
    subroutines: Option<usize>,
    store: Option<usize>,
    /// The list of the store that a glyph's program begins with.
    list: u16,
    matrix: Option<Matrix>,
    /// Where the names of the glyphs stand, or one of three lists that every reader has.
    charset: usize,
}

impl Dict {
    fn read(bytes: Bytes<'_>) -> Option<Dict> {
        let mut dict = Dict::default();
        // The operands of the next operator: whole numbers, and where each begins.
        let mut held: Vec<(Option<i32>, usize)> = Vec::new();
        let mut at = 0;
        while let Some(first) = bytes.u8(at) {
            let start = at;
            at += 1;
            let whole = match first {
                28 => bytes.i16(at).map(i32::from),
                29 => bytes.u32(at).map(u32::cast_signed),
                32..=246 => Some(i32::from(first) - 139),
                247..=250 => Some((i32::from(first) - 247) * 256 + i32::from(bytes.u8(at)?) + 108),
                251..=254 => Some(-(i32::from(first) - 251) * 256 - i32::from(bytes.u8(at)?) - 108),
                _ => None,
            };
            at += match first {
                28 => 2,
                29 => 4,
                247..=254 => 1,
                30 => {
                    let rest = bytes.from(at)?;
                    let end = rest.0.iter().position(|v| v & 15 == 15 || v >> 4 == 15);
                    end? + 1
                }
                _ => 0,
            };
            if matches!(first, 28..=30 | 32..=254) {
                held.push((whole, start));
                continue;
            }
            let last = held.last().and_then(|v| v.0);
            let place = last.and_then(|v| usize::try_from(v).ok());
            match first {
                12 => {
                    let second = bytes.u8(at)?;
                    at += 1;
                    match second {
                        7 => dict.matrix = held.first().and_then(|v| Matrix::read(bytes, v.1)),
                        36 => dict.fonts = place,
                        37 => dict.select = place,
                        _ => {}
                    }
                }
                15 => dict.charset = place?,
                17 => dict.programs = place,
                18 => {
                    if let [(Some(len), _), (Some(at), _), ..] = held[..] {
                        dict.private = Some((at.try_into().ok()?, len.try_into().ok()?));
                    }
                }
                19 => dict.subroutines = place,
                22 => dict.list = last? as u16,
                24 => dict.store = place,
                // `blend`, whose results the next operator takes: hints alone have them.
                23 => continue,
                _ => {}
            }
            held.clear();
        }
        Some(dict)
    }
}

/// "Real Number Operands": the digits of a number, its sign, and how many tens it is to be multiplied with.
struct Decimal {
    digits: i32,
    is_negative: bool,
    /// How many digits stand before the point and behind it, but for the zeros in front, which the exponent has.
    whole: i32,
    part: i32,
    exponent: i32,
}

/// Digits past these are dropped.
const MOST_DIGITS: i32 = 0xCCC_CCCC;
const MOST_WHOLE: i32 = 0x7FFF;

fn tens(count: i32) -> i32 {
    10_i32.wrapping_pow(count.unsigned_abs())
}

/// A number of a matrix with as many digits as 16.16 holds, the tens it is to be multiplied with, and where the next begins.
fn scaled(bytes: Bytes<'_>, at: usize) -> Option<(i32, i32, usize)> {
    let first = bytes.u8(at)?;
    let (whole, len) = match first {
        28 => (bytes.i16(at + 1)?.into(), 3),
        29 => (bytes.u32(at + 1)?.cast_signed(), 5),
        30 => {
            let (decimal, end) = Decimal::read(bytes, at + 1)?;
            let (v, exponent) = decimal.scaled();
            return Some((v, exponent, end));
        }
        32..=246 => (i32::from(first) - 139, 1),
        247..=250 => (
            (i32::from(first) - 247) * 256 + i32::from(bytes.u8(at + 1)?) + 108,
            2,
        ),
        251..=254 => (
            -(i32::from(first) - 251) * 256 - i32::from(bytes.u8(at + 1)?) - 108,
            2,
        ),
        _ => return None,
    };
    if whole <= MOST_WHOLE {
        return Some((of(whole), 0, at + len));
    }
    let digits = whole.ilog10() as i32 + 1;
    let by = match whole - tens(digits - 5) > MOST_WHOLE {
        true => digits - 4,
        false => digits - 5,
    };
    Some((over(whole, tens(by)), by, at + len))
}

impl Decimal {
    fn read(bytes: Bytes<'_>, mut at: usize) -> Option<(Decimal, usize)> {
        let mut v = Decimal {
            digits: 0,
            is_negative: false,
            whole: 0,
            part: 0,
            exponent: 0,
        };
        // 0 before the point, 1 behind it, and 2 in the exponent.
        let (mut phase, mut exponent, mut is_small) = (0, 0_i32, false);
        loop {
            let byte = bytes.u8(at)?;
            at += 1;
            for half in [byte >> 4, byte & 15] {
                let digit = i32::from(half);
                match (phase, half) {
                    (0, 0..=9) if v.digits >= MOST_DIGITS => v.exponent += 1,
                    (0, 0..=9) if digit != 0 || v.digits != 0 => {
                        v.digits = v.digits * 10 + digit;
                        v.whole += 1;
                    }
                    (0, 0..=9) => {}
                    (1, 0) if v.digits == 0 => v.exponent -= 1,
                    (1, 0..=9) if v.digits < MOST_DIGITS && v.part < 9 => {
                        v.digits = v.digits * 10 + digit;
                        v.part += 1;
                    }
                    (1, 0..=9) => {}
                    (2, 0..=9) => exponent = (exponent * 10 + digit).min(10_000),
                    (0, 14) => v.is_negative = true,
                    (0, 10) => phase = 1,
                    (0 | 1, 11) => phase = 2,
                    (0 | 1, 12) => (phase, is_small) = (2, true),
                    _ => {
                        v.exponent += if is_small { -exponent } else { exponent };
                        return Some((v, at));
                    }
                }
            }
        }
    }

    /// As FreeType's `cff_parse_fixed_dynamic` keeps the digits.
    fn scaled(&self) -> (i32, i32) {
        if self.digits == 0 {
            return (0, 0);
        }
        let mut digits = self.digits;
        let count = self.part + self.whole;
        let mut exponent = self.exponent + self.whole;
        let (v, exponent) = if count > 5 {
            let by = match digits / tens(count - 5) > MOST_WHOLE {
                true => 4,
                false => 5,
            };
            (over(digits, tens(count - by)), exponent - by)
        } else if digits > MOST_WHOLE {
            (over(digits, 10), exponent - count + 1)
        } else {
            let to = exponent.min(5);
            if exponent > 0 && to > count {
                exponent -= to;
                digits *= tens(to - count);
                if digits > MOST_WHOLE {
                    digits /= 10;
                    exponent += 1;
                }
            } else {
                exponent -= count;
            }
            (of(digits), exponent)
        };
        let v = if self.is_negative {
            v.wrapping_neg()
        } else {
            v
        };
        (v, exponent)
    }
}

impl Matrix {
    /// The six numbers from `at` on, all of the same tens. None for a matrix that draws nothing, or is too far from a thousandth.
    fn read(bytes: Bytes<'_>, mut at: usize) -> Option<Matrix> {
        let mut all = [(0, 0); 6];
        for one in &mut all {
            let (v, exponent, end) = scaled(bytes, at)?;
            *one = (v, exponent);
            at = end;
        }
        let exponents = all.iter().filter(|one| one.0 != 0).map(|one| one.1);
        let (least, most) = (exponents.clone().min()?, exponents.max()?);
        ((-9..=0).contains(&most) && most - least <= 9).then_some(())?;
        let all = all.map(|(v, exponent)| {
            if v == 0 {
                return 0;
            }
            let by = i64::from(tens(most - exponent));
            let half = if v < 0 { -(by / 2) } else { by / 2 };
            let v = (i64::from(v) + half).clamp(i32::MIN.into(), i32::MAX.into());
            (v / by) as i32
        });
        let matrix = Matrix {
            all,
            units: tens(most),
        };
        (!matrix.is_flat()).then_some(matrix)
    }

    /// Whether it puts all points on a line, or nearly.
    fn is_flat(&self) -> bool {
        let [xx, yx, xy, yy, ..] = self.all.map(i64::from);
        let bits = xx.abs() | yx.abs() | xy.abs() | yy.abs();
        if bits == 0 || bits > i32::MAX.into() {
            return true;
        }
        let by = (bits.ilog2() as i32 - 12).max(0);
        // The shifted ones are compared as they are, and the area with twice as many bits.
        let [xx, yx, xy, yy] = [xx, yx, xy, yy].map(|v| v >> by);
        32 * (xx * yy - xy * yx).abs() <= xx * xx + xy * xy + yx * yx + yy * yy
    }

    /// The same with 1 for its height.
    fn normal(self) -> Matrix {
        let factor = match self.all[3] {
            0 => self.all[1].wrapping_abs(),
            v => v.wrapping_abs(),
        };
        let (mut all, mut units) = (self.all, self.units);
        if factor != ONE {
            units = over(units, factor);
            all = all.map(|v| over(v, factor));
        }
        (all[4], all[5]) = (all[4] >> 16, all[5] >> 16);
        Matrix { all, units }
    }

    /// What a font's own matrix and one of its parts' are together.
    fn with(self, part: Matrix) -> Matrix {
        let by = match self.units > 1 && part.units > 1 {
            true => self.units.min(part.units),
            false => 1,
        };
        let (a, b) = (self.all, part.all);
        let sum = |i: usize, j: usize, k: usize, l: usize| {
            times_over(a[i], b[j], of(by)).wrapping_add(times_over(a[k], b[l], of(by)))
        };
        let all = [
            sum(0, 0, 2, 1),
            sum(1, 0, 3, 1),
            sum(0, 2, 2, 3),
            sum(1, 2, 3, 3),
            sum(0, 4, 2, 5),
            sum(1, 4, 3, 5),
        ];
        let units = times_over(part.units, self.units, by);
        Matrix { all, units }.normal()
    }
}

/// The table as a glyph's program sees it.
struct Program<'a> {
    table: Bytes<'a>,
    is_two: bool,
    programs: Index<'a>,
    local: Index<'a>,
    global: Index<'a>,
    store: Option<Bytes<'a>>,
    charset: usize,
    coords: &'a Coords,
}

impl<'a> Font<'a> for Program<'a> {
    fn local(&self, number: i32) -> Option<Bytes<'a>> {
        self.local.called(number)
    }

    fn global(&self, number: i32) -> Option<Bytes<'a>> {
        self.global.called(number)
    }

    fn standard(&self, code: i32) -> Option<Bytes<'a>> {
        (!self.is_two).then_some(())?;
        self.programs.get(self.glyph(standard(code)?)?)
    }

    fn weights(&self, list: u16) -> Option<Vec<i32>> {
        variations::weights(self.store?, list, self.coords)
    }
}

/// "Appendix B: Predefined Encodings", the standard one: the number of the name that a code has.
fn standard(code: i32) -> Option<u16> {
    let name = match code {
        32..=126 => code - 31,
        161..=175 => code - 65,
        177..=180 => code - 66,
        182..=189 => code - 67,
        191 => 123,
        193..=200 => code - 69,
        202..=203 => code - 70,
        205..=208 => code - 71,
        225 => 138,
        227 => 139,
        232..=235 => code - 92,
        241 => 144,
        245 => 145,
        248..=251 => code - 102,
        0..=255 => 0,
        _ => return None,
    };
    Some(name as u16)
}

impl Program<'_> {
    /// "Charsets": the glyph of a name by its number.
    fn glyph(&self, name: u16) -> Option<usize> {
        // ISOAdobe, whose glyphs are in the order of their names. The two of expert fonts have no letters.
        if name == 0 || self.charset <= 2 {
            return (self.charset == 0 || name == 0).then_some(name.into());
        }
        let bytes = self.table.from(self.charset)?;
        let format = bytes.u8(0)?;
        let (mut glyph, mut at) = (1, 1);
        while glyph < self.programs.count {
            let first = bytes.u16(at)?;
            let more = match format {
                0 => 0,
                1 => bytes.u8(at + 2)?.into(),
                _ => bytes.u16(at + 2)?,
            };
            if let Some(i) = name.checked_sub(first).filter(|i| *i <= more) {
                return Some(glyph + usize::from(i)).filter(|glyph| *glyph < self.programs.count);
            }
            glyph += 1 + usize::from(more);
            at += 2 + usize::from(format.min(2));
        }
        None
    }
}

/// "FDSelect": the number of the part of the font that a glyph is of.
fn part(bytes: Bytes<'_>, glyph: u16) -> Option<usize> {
    match bytes.u8(0)? {
        0 => bytes.u8(1 + usize::from(glyph)).map(usize::from),
        3 => {
            let first = |i: usize| bytes.u16(3 + 3 * i);
            let count = usize::from(bytes.u16(1)?);
            let i = (0..count).rfind(|i| first(*i).is_some_and(|first| first <= glyph))?;
            bytes.u8(5 + 3 * i).map(usize::from)
        }
        4 => {
            let first = |i: usize| bytes.u32(5 + 6 * i);
            let count = bytes.u32(1)? as usize;
            let count = count.min(bytes.0.len() / 6);
            let i = (0..count).rfind(|i| first(*i).is_some_and(|first| first <= glyph.into()))?;
            bytes.u16(9 + 6 * i).map(usize::from)
        }
        _ => None,
    }
}

/// What a font paints for a glyph at a size, or nothing where it has neither table.
pub fn draw(
    tables: &Tables,
    coords: &Coords,
    units: u16,
    glyph: u16,
    size: f32,
) -> Option<Drawing> {
    let two = tables.get(b"CFF2");
    let is_two = !two.is_empty();
    let table = if is_two { two } else { tables.get(b"CFF ") };
    let head = usize::from(table.u8(2)?);
    let (top, global) = if is_two {
        let len = usize::from(table.u16(3)?);
        let top = Bytes(table.0.get(head..head + len)?);
        (top, Index::read(table.from(head + len)?, true)?.0)
    } else {
        // The names, the dictionaries, the texts and the subroutines.
        let mut at = head;
        let mut next = || {
            let (index, len) = Index::read(table.from(at)?, false)?;
            at += len;
            Some(index)
        };
        let (_, tops, _, global) = (next()?, next()?, next()?, next()?);
        (tops.get(0)?, global)
    };
    let top = Dict::read(top)?;
    let index = |at: Option<usize>| Some(Index::read(table.from(at?)?, is_two)?.0);
    let programs = index(top.programs)?;
    let fonts = index(top.fonts).unwrap_or_default();
    let font = match fonts.count {
        0 => Dict {
            private: top.private,
            ..Dict::default()
        },
        _ => {
            let select = top.select.and_then(|at| table.from(at));
            let part = select.and_then(|select| part(select, glyph)).unwrap_or(0);
            Dict::read(fonts.get(part)?)?
        }
    };
    let (at, len) = font.private.or((fonts.count == 0).then_some((0, 0)))?;
    let private = Dict::read(Bytes(table.0.get(at..at.checked_add(len)?)?))?;
    let local = index(private.subroutines.map(|by| at + by)).unwrap_or_default();
    // Before the store stands its length.
    let store = top.store.filter(|_| is_two);
    let program = Program {
        table,
        is_two,
        programs,
        local,
        global,
        store: store.and_then(|at| table.from(at.checked_add(2)?)),
        charset: top.charset,
        coords,
    };
    let own = top.matrix.map(Matrix::normal);
    let matrix = match (own, font.matrix) {
        (Some(own), Some(part)) => Some(own.with(part)),
        (own, part) => own.or(part.map(Matrix::normal)),
    };
    let mut scale = over((size * 64.0) as i32, units.into());
    if let Some(matrix) = matrix.filter(|matrix| matrix.units != i32::from(units)) {
        scale = times_over(scale, units.into(), matrix.units);
    }
    let matrix = matrix.map(|matrix| matrix.all);
    let mut scaled = Scaled {
        pen: Pen::default(),
        matrix: matrix.filter(|matrix| *matrix != [ONE, 0, 0, ONE, 0, 0]),
        scale,
        start: None,
        waits: None,
        is_open: false,
    };
    let bytes = programs.get(glyph.into())?;
    charstring::run(bytes, &program, private.list, &mut scaled)?;
    scaled.close();
    Some(scaled.pen.end())
}

/// A piece that is drawn once it is known what follows it.
#[derive(Clone, Copy)]
enum Waiting {
    Go([i32; 2]),
    Line([i32; 2]),
    Cubic([[i32; 2]; 3]),
}

/// Scales the points and leaves out what goes nowhere, as skrifa's `TransformSink` and `NopFilterSink`.
struct Scaled {
    pen: Pen,
    matrix: Option<[i32; 6]>,
    scale: i32,
    start: Option<[i32; 2]>,
    waits: Option<Waiting>,
    is_open: bool,
}

fn pixels(point: [i32; 2]) -> [f32; 2] {
    point.map(|v| v as f32 / 65536.0)
}

impl Scaled {
    /// In 1/64 of a pixel, rounded, with 16 bits behind the point.
    fn put(&self, point: [i32; 2]) -> [i32; 2] {
        let [mut x, mut y] = point.map(|v| times(v, 0x400) >> 10);
        if let Some([xx, yx, xy, yy, dx, dy]) = self.matrix {
            let sum =
                |a: i32, b: i32, by: i32| times(x, a).wrapping_add(times(y, b)).wrapping_add(by);
            (x, y) = (sum(xx, xy, dx), sum(yx, yy, dy));
        }
        [x, y].map(|v| times(v, self.scale).wrapping_shl(10))
    }

    fn flush(&mut self, closes: bool) {
        match self.waits.take() {
            Some(Waiting::Go(to)) if !closes => {
                self.is_open = true;
                self.pen.go(pixels(to));
                self.start = Some(to);
            }
            Some(Waiting::Line(to)) if !closes || self.start != Some(to) => {
                self.pen.line(pixels(to));
            }
            Some(Waiting::Cubic([one, two, to])) => {
                self.pen.cubic(pixels(one), pixels(two), pixels(to));
            }
            _ => {}
        }
    }
}

impl Sink for Scaled {
    fn go(&mut self, to: [i32; 2]) {
        self.waits = Some(Waiting::Go(self.put(to)));
    }

    fn line(&mut self, to: [i32; 2]) {
        let to = self.put(to);
        let at = self.waits.map(|waits| match waits {
            Waiting::Go(at) | Waiting::Line(at) | Waiting::Cubic([_, _, at]) => at,
        });
        if at != Some(to) {
            self.flush(false);
            self.waits = Some(Waiting::Line(to));
        }
    }

    fn cubic(&mut self, points: [[i32; 2]; 3]) {
        self.flush(false);
        self.waits = Some(Waiting::Cubic(points.map(|point| self.put(point))));
    }

    fn close(&mut self) {
        self.flush(true);
        if std::mem::take(&mut self.is_open) {
            self.pen.close();
        }
    }
}
