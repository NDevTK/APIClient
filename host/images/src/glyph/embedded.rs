//! Which of a font's strikes a size takes and what it has of a glyph: Skia's fontations/src/bitmap.rs over OpenType's 'sbix', 'CBLC'
//! and 'CBDT'.

use super::Asked;

/// A glyph's picture as its strike has it.
#[derive(Debug, PartialEq)]
pub struct Embedded<'a> {
    pub png: &'a [u8],
    /// The size in pixels the strike was drawn for.
    pub ppem: f32,
    /// From the pen to the picture's corner in the font's units, then in the strike's pixels, up being more.
    pub bearing: (f32, f32),
    pub inner: (f32, f32),
    /// That corner is the lower left one, as 'sbix' has it, and not the upper left.
    pub from_bottom: bool,
    pub advance: Option<f32>,
    pub units_per_em: f32,
}

/// A font's bytes, or a part of them. Reading past the end is None.
#[derive(Clone, Copy)]
struct Bytes<'a>(&'a [u8]);

impl<'a> Bytes<'a> {
    fn array<const N: usize>(self, at: usize) -> Option<[u8; N]> {
        self.0.get(at..)?.first_chunk().copied()
    }
    fn u8(self, at: usize) -> Option<u8> {
        self.0.get(at).copied()
    }
    fn i8(self, at: usize) -> Option<f32> {
        self.u8(at).map(|b| f32::from(b.cast_signed()))
    }
    fn u16(self, at: usize) -> Option<u16> {
        self.array(at).map(u16::from_be_bytes)
    }
    fn i16(self, at: usize) -> Option<i16> {
        self.array(at).map(i16::from_be_bytes)
    }
    fn u32(self, at: usize) -> Option<usize> {
        self.array(at).map(|b| u32::from_be_bytes(b) as usize)
    }
    fn from(self, at: usize) -> Option<Bytes<'a>> {
        self.0.get(at..).map(Bytes)
    }
    fn part(self, at: usize, len: usize) -> Option<Bytes<'a>> {
        self.0.get(at..at.checked_add(len)?).map(Bytes)
    }
}

/// OpenType's "Organization of an OpenType Font": a face's table directory, a collection's by the face's place in it.
struct Face<'a> {
    file: Bytes<'a>,
    directory: usize,
}

impl<'a> Face<'a> {
    fn new(font: &'a [u8], face: u32) -> Option<Face<'a>> {
        let file = Bytes(font);
        let directory = match (&file.array(0)?, face) {
            (b"ttcf", _) if (face as usize) < file.u32(8)? => file.u32(12 + 4 * face as usize)?,
            (b"ttcf", _) => return None,
            (_, 0) => 0,
            _ => return None,
        };
        Some(Face { file, directory })
    }

    fn table(&self, tag: &[u8; 4]) -> Option<Bytes<'a>> {
        let directory = self.file.from(self.directory)?;
        let record = (0..usize::from(directory.u16(4)?))
            .filter_map(|i| directory.part(12 + 16 * i, 16))
            .find(|record| record.0.starts_with(tag))?;
        self.file.part(record.u32(8)?, record.u32(12)?)
    }
}

/// Of the strikes' sizes the least that is no smaller than what is asked, or else the largest.
fn best(sizes: impl Iterator<Item = f32>, asked: f32) -> Option<usize> {
    let better = |best: (usize, f32), next: (usize, f32)| {
        let nearer = next.1 >= asked && next.1 < best.1 || best.1 < asked && next.1 > best.1;
        if nearer { next } else { best }
    };
    sizes.enumerate().reduce(better).map(|(at, _)| at)
}

pub fn find(font: &[u8], asked: Asked) -> Option<Embedded<'_>> {
    let face = Face::new(font, asked.face)?;
    let units_per_em = f32::from(face.table(b"head")?.u16(18)?);
    if units_per_em == 0.0 {
        return None;
    }
    let mut found = sbix(&face, asked).or_else(|| cblc(&face, asked))?;
    found.units_per_em = units_per_em;
    Some(found).filter(|f| f.ppem > 0.0)
}

fn sbix<'a>(face: &Face<'a>, asked: Asked) -> Option<Embedded<'a>> {
    let table = face.table(b"sbix")?;
    let strikes: Vec<Bytes> = (0..table.u32(4)?)
        .map_while(|i| table.u32(8 + 4 * i))
        .filter_map(|at| table.from(at).filter(|s| s.0.len() >= 4))
        .collect();
    let ppem = |s: &Bytes| f32::from(s.u16(0).expect("four bytes"));
    let strike = strikes[best(strikes.iter().map(ppem), asked.size)?];
    let glyph = usize::from(asked.glyph);
    if asked.glyph >= face.table(b"maxp")?.u16(4)? {
        return None;
    }
    let (at, end) = (strike.u32(4 + 4 * glyph)?, strike.u32(8 + 4 * glyph)?);
    let data = strike.part(at, end.checked_sub(at)?)?;
    let origin = (data.i16(0)?, data.i16(2)?);
    Some(Embedded {
        png: data.from(8)?.0,
        ppem: ppem(&strike),
        bearing: (left_side_bearing(face, glyph), lowest(face, glyph)),
        inner: (origin.0.into(), origin.1.into()),
        from_bottom: true,
        advance: None,
        units_per_em: 0.0,
    })
}

/// 'hmtx's lsb of a glyph, or 0.
fn left_side_bearing(face: &Face, glyph: usize) -> f32 {
    let of = || {
        let (hmtx, long) = (face.table(b"hmtx")?, face.table(b"hhea")?.u16(34)?);
        let long = usize::from(long);
        match glyph.checked_sub(long) {
            None => hmtx.i16(4 * glyph + 2),
            Some(short) => hmtx.i16(4 * long + 2 * short),
        }
    };
    of().unwrap_or(0).into()
}

/// The least y of a glyph's outline in 'glyf', or 0.
fn lowest(face: &Face, glyph: usize) -> f32 {
    let of = || {
        let loca = face.table(b"loca")?;
        let (at, end) = if face.table(b"head")?.i16(50)? == 0 {
            let short = |i| Some(2 * usize::from(loca.u16(2 * i)?));
            (short(glyph)?, short(glyph + 1)?)
        } else {
            (loca.u32(4 * glyph)?, loca.u32(4 * glyph + 4)?)
        };
        let outline = face.table(b"glyf")?.part(at, end.checked_sub(at)?)?;
        outline.i16(4)
    };
    of().unwrap_or(0).into()
}

/// A glyph's bitmap metrics: its bearings and advance, of a strike's pixels.
type Metrics = (f32, f32, f32);

fn small(metrics: Bytes) -> Option<Metrics> {
    Some((metrics.i8(2)?, metrics.i8(3)?, metrics.u8(4)?.into()))
}

/// The horizontal ones, which stand where the small ones do.
fn big(metrics: Bytes) -> Option<Metrics> {
    metrics.part(0, 8).and_then(small)
}

fn cblc<'a>(face: &Face<'a>, asked: Asked) -> Option<Embedded<'a>> {
    let (table, data) = (face.table(b"CBLC")?, face.table(b"CBDT")?);
    let strikes: Vec<Bytes> = (0..table.u32(4)?)
        .map_while(|i| table.part(8 + 48 * i, 48))
        .collect();
    let ppem = |s: &Bytes| f32::from(s.u8(45).expect("a record's bytes"));
    let strike = strikes[best(strikes.iter().map(ppem), asked.size)?];
    let subtables = table.from(strike.u32(0)?)?;
    let has = |i: usize| {
        let record = subtables.part(8 * i, 8)?;
        let glyphs = record.u16(0)?..=record.u16(2)?;
        glyphs.contains(&asked.glyph).then(|| {
            Some((
                asked.glyph - glyphs.start(),
                subtables.from(record.u32(4)?)?,
            ))
        })
    };
    let count = strike.u32(8)?.min(subtables.0.len() / 8);
    let (nth, subtable) = (0..count).find_map(has)??;
    let (at, len, stated) = located(subtable, nth.into(), asked.glyph)?;
    let glyph = data.part(subtable.u32(4)?.checked_add(at)?, len)?;
    let ((left, top, advance), png) = match subtable.u16(2)? {
        17 => (small(glyph)?, glyph.from(5)?),
        18 => (big(glyph)?, glyph.from(8)?),
        19 => (stated?, glyph),
        _ => return None,
    };
    Some(Embedded {
        png: png.part(4, png.u32(0)?)?.0,
        ppem: ppem(&strike),
        bearing: (0.0, 0.0),
        inner: (left, top),
        from_bottom: false,
        advance: Some(advance),
        units_per_em: 0.0,
    })
}

/// Where an IndexSubtable has the data of its `nth` glyph: from its imageDataOffset, how long, and the metrics it states for all.
fn located(s: Bytes, nth: usize, glyph: u16) -> Option<(usize, usize, Option<Metrics>)> {
    let between = |at: usize, end: usize| Some((at, end.checked_sub(at)?, None));
    match s.u16(0)? {
        1 => between(s.u32(8 + 4 * nth)?, s.u32(12 + 4 * nth)?),
        3 => between(s.u16(8 + 2 * nth)?.into(), s.u16(10 + 2 * nth)?.into()),
        2 => {
            let size = s.u32(8)?;
            Some((size.checked_mul(nth)?, size, big(s.from(12)?)))
        }
        4 => {
            let pairs = s.from(12)?;
            let is = |i: &usize| pairs.u16(4 * i) == Some(glyph);
            let i = (0..s.u32(8)?.min(pairs.0.len() / 4)).find(is)?;
            between(pairs.u16(4 * i + 2)?.into(), pairs.u16(4 * i + 6)?.into())
        }
        5 => {
            let (size, ids) = (s.u32(8)?, s.from(24)?);
            let is = |i: &usize| ids.u16(2 * i) == Some(glyph);
            let i = (0..s.u32(20)?.min(ids.0.len() / 2)).find(is)?;
            Some((size.checked_mul(i)?, size, big(s.from(12)?)))
        }
        _ => None,
    }
}
