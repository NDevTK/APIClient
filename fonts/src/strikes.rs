//! The pictures that a font has of its glyphs: OpenType 1.9.1 sbix, or CBLC with CBDT. Which of them a size takes, and where it stands, are
//! as in Skia's src/ports/fontations/src/bitmap.rs. Its file is a PNG, which whoever paints it reads.
//!
//! Residual. Not covered: the layers of COLR, the drawings of SVG, and the grey bitmaps of EBLC and CBLC. The next diff builds: COLR version
//! 0, outlines over one another. Absence shows as: an emoji of a page's own font in the colour of the text.

use crate::table::{Bytes, Tables};
use std::ops::Range;
use std::sync::Arc;

/// A picture of a glyph, for one size of the text.
#[derive(Clone, PartialEq, Debug)]
pub struct Picture {
    font: Arc<[u8]>,
    file: Range<usize>,
    /// How many pixels of a text are one of the picture's.
    pub scale: f32,
    /// From the origin of the glyph to a corner of the picture in pixels of the text, y growing downwards.
    corner: [f32; 2],
    /// Whether that is the lower left one, and not the upper left.
    is_lower: bool,
    advance: Option<f32>,
}

impl Picture {
    /// Its file.
    pub fn png(&self) -> &[u8] {
        &self.font[self.file.clone()]
    }

    /// What no other picture has as long as this one is there.
    pub fn name(&self) -> (usize, usize) {
        (self.font.as_ptr() as usize, self.file.start)
    }

    /// The left, the upper, the right and the lower side of the picture, of so many pixels by itself, from the origin of its glyph.
    pub fn sides(&self, size: [u32; 2]) -> [f32; 4] {
        let [width, height] = size.map(|side| side as f32 * self.scale);
        let [left, corner] = self.corner;
        let top = if self.is_lower {
            corner - height
        } else {
            corner
        };
        [left, top, left + width, top + height]
    }
}

/// Whether a font has any.
pub fn has(tables: &Tables) -> bool {
    [b"sbix", b"CBLC"].map(|tag| !tables.get(tag).is_empty()) != [false; 2]
}

/// How wide a glyph is that has a picture, in pixels, where the picture says so.
pub fn advance(tables: &Tables, units: u16, glyph: u16, size: f32) -> Option<f32> {
    picture(tables, units, glyph, size)?.advance
}

/// The picture of a glyph for a text of this size in pixels.
pub fn picture(tables: &Tables, units: u16, glyph: u16, size: f32) -> Option<Picture> {
    // Blink gives Skia a whole number of hundredths: FontDescription::EffectiveFontSize.
    let size = (size * 100.0).floor() / 100.0;
    let of = of_sbix(tables, glyph, size).or_else(|| of_cblc(tables, glyph, size))?;
    (of.per_em > 0.0).then_some(())?;
    let scale = size / of.per_em;
    let unit = size / f32::from(units);
    let font = tables.bytes().clone();
    let start = of.png.as_ptr() as usize - font.as_ptr() as usize;
    Some(Picture {
        file: start..start + of.png.len(),
        font,
        scale,
        corner: [
            of.bearing[0] * unit + of.inner[0] * scale,
            -(of.bearing[1] * unit) - of.inner[1] * scale,
        ],
        is_lower: of.is_lower,
        advance: of.advance.map(|advance| advance * scale),
    })
}

/// A glyph as its strike has it.
struct Found<'a> {
    png: &'a [u8],
    /// The size in pixels that the strike was drawn for.
    per_em: f32,
    /// From the origin to the corner in the font's units, and from there on in the strike's pixels, y growing upwards.
    bearing: [f32; 2],
    inner: [f32; 2],
    is_lower: bool,
    advance: Option<f32>,
}

/// Of the strikes' sizes the least that is no smaller than what is asked for, or else the largest.
fn best(sizes: impl Iterator<Item = f32>, asked: f32) -> Option<usize> {
    let better = |best: (usize, f32), next: (usize, f32)| {
        let is_nearer = next.1 >= asked && next.1 < best.1 || best.1 < asked && next.1 > best.1;
        if is_nearer { next } else { best }
    };
    sizes.enumerate().reduce(better).map(|(at, _)| at)
}

fn of_sbix(tables: &Tables, glyph: u16, size: f32) -> Option<Found<'_>> {
    let table = tables.get(b"sbix");
    let strikes: Vec<Bytes<'_>> = (0..table.u32(4)? as usize)
        .map_while(|i| table.u32(8 + 4 * i))
        .filter_map(|at| table.from(at as usize).filter(|own| own.0.len() >= 4))
        .collect();
    let per_em = |of: &Bytes<'_>| f32::from(of.u16(0).expect("four bytes"));
    let strike = strikes[best(strikes.iter().map(per_em), size)?];
    (glyph < tables.get(b"maxp").u16(4)?).then_some(())?;
    let at = 4 + 4 * usize::from(glyph);
    let (start, end) = (strike.u32(at)?, strike.u32(at + 4)?);
    let data = strike.part(start as usize, end.checked_sub(start)? as usize)?;
    Some(Found {
        png: data.from(8)?.0,
        per_em: per_em(&strike),
        bearing: [bearing(tables, glyph.into()), lowest(tables, glyph.into())],
        inner: [data.i16(0)?.into(), data.i16(2)?.into()],
        is_lower: true,
        advance: None,
    })
}

/// How far the outline of a glyph begins from its origin by `hmtx`, or 0.
fn bearing(tables: &Tables, glyph: usize) -> f32 {
    let (hmtx, long) = (tables.get(b"hmtx"), tables.get(b"hhea").u16(34));
    let long = usize::from(long.unwrap_or(0));
    let at = match glyph.checked_sub(long) {
        None => 4 * glyph + 2,
        Some(short) => 4 * long + 2 * short,
    };
    hmtx.i16(at).unwrap_or(0).into()
}

/// The least y of the outline of a glyph in `glyf`, or 0.
fn lowest(tables: &Tables, glyph: usize) -> f32 {
    let of = || {
        let loca = tables.get(b"loca");
        let is_short = tables.get(b"head").i16(50)? == 0;
        let place = |glyph: usize| match is_short {
            true => Some(2 * usize::from(loca.u16(2 * glyph)?)),
            false => Some(loca.u32(4 * glyph)? as usize),
        };
        let (start, end) = (place(glyph)?, place(glyph + 1)?);
        let outline = tables.get(b"glyf").part(start, end.checked_sub(start)?)?;
        outline.i16(4)
    };
    of().unwrap_or(0).into()
}

/// The bearings and the advance of a bitmap in pixels of its strike: SmallGlyphMetrics, and the horizontal ones of BigGlyphMetrics, which
/// stand where those do.
type Measures = ([f32; 2], f32);

fn measures(of: Bytes<'_>) -> Option<Measures> {
    let signed = |at| of.u8(at).map(|byte| f32::from(byte.cast_signed()));
    Some(([signed(2)?, signed(3)?], of.u8(4)?.into()))
}

fn of_cblc(tables: &Tables, glyph: u16, size: f32) -> Option<Found<'_>> {
    let (table, data) = (tables.get(b"CBLC"), tables.get(b"CBDT"));
    let strikes: Vec<Bytes<'_>> = (0..table.u32(4)? as usize)
        .map_while(|i| table.part(8 + 48 * i, 48))
        .collect();
    let per_em = |of: &Bytes<'_>| f32::from(of.u8(45).expect("48 bytes"));
    let strike = strikes[best(strikes.iter().map(per_em), size)?];
    let subtables = table.from(strike.u32(0)? as usize)?;
    let count = (strike.u32(8)? as usize).min(subtables.0.len() / 8);
    let (within, subtable) = (0..count).find_map(|i| {
        let row = subtables.part(8 * i, 8)?;
        let (first, last) = (row.u16(0)?, row.u16(2)?);
        (first..=last)
            .contains(&glyph)
            .then(|| Some((glyph - first, subtables.from(row.u32(4)? as usize)?)))
    })??;
    let (at, len, of_all) = located(subtable, within.into(), glyph)?;
    let start = subtable.u32(4)? as usize;
    let own = data.part(start.checked_add(at)?, len)?;
    let ((inner, advance), png) = match subtable.u16(2)? {
        17 => (measures(own)?, own.from(5)?),
        18 => (measures(own)?, own.from(8)?),
        19 => (of_all?, own),
        _ => return None,
    };
    Some(Found {
        png: png.part(4, png.u32(0)? as usize)?.0,
        per_em: per_em(&strike),
        bearing: [0.0; 2],
        inner,
        is_lower: false,
        advance: Some(advance),
    })
}

/// Where an IndexSubtable has the data of its glyph number `within`, how long that is, and the measures that it has for all.
fn located(
    table: Bytes<'_>,
    within: usize,
    glyph: u16,
) -> Option<(usize, usize, Option<Measures>)> {
    let between = |start: usize, end: usize| Some((start, end.checked_sub(start)?, None));
    let long = |at: usize| table.u32(at).map(|v| v as usize);
    let short = |of: Bytes<'_>, at: usize| of.u16(at).map(usize::from);
    let same = |at: usize| {
        let size = long(8)?;
        Some((size.checked_mul(at)?, size, measures(table.from(12)?)))
    };
    match table.u16(0)? {
        1 => between(long(8 + 4 * within)?, long(12 + 4 * within)?),
        2 => same(within),
        3 => between(
            short(table, 8 + 2 * within)?,
            short(table, 10 + 2 * within)?,
        ),
        4 => {
            let pairs = table.from(12)?;
            let mut all = 0..long(8)?.min(pairs.0.len() / 4);
            let at = 4 * all.find(|i| pairs.u16(4 * i) == Some(glyph))?;
            between(short(pairs, at + 2)?, short(pairs, at + 6)?)
        }
        5 => {
            let glyphs = table.from(24)?;
            let mut all = 0..long(20)?.min(glyphs.0.len() / 2);
            same(all.find(|i| glyphs.u16(2 * i) == Some(glyph))?)
        }
        _ => None,
    }
}
