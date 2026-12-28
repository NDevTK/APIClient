//! One font's bytes: how high its lines are, which glyphs a text has and how wide they are. It knows no machine's families and no CSS,
//! and it runs in a sandbox alone, since the bytes are a stranger's.
//!
#![forbid(unsafe_code)]

mod cff;
mod characters;
mod charstring;
mod drawing;
mod fixed;
mod glyf;
pub mod shape;
mod strikes;
pub mod table;
#[cfg(test)]
mod tests;
mod unpack;
mod variations;

use drawing::Drawings;
pub use drawing::{Drawing, Piece};
use std::sync::Arc;
pub use strikes::Picture;
use table::{Bytes, Tables};

/// One font of a file.
#[derive(Clone, Debug)]
pub struct Face {
    tables: Tables,
    units_per_em: u16,
    /// Where the chosen subtable of `cmap` begins.
    characters: Option<usize>,
    /// How many glyphs have a width of their own.
    widths: u16,
    drawings: Drawings,
    shapes: shape::Shapes,
    has_pictures: bool,
    /// Where on its axes it is taken, empty at the default place.
    place: Vec<i16>,
    /// As its bytes have it at that place.
    look: Look,
    made: Made,
}

/// How a font looks by itself.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Look {
    /// From 1 to 1000.
    pub weight: f32,
    pub is_slanted: bool,
}

/// css-fonts-4 §7.3 Synthesized faces: what is made of a font that has none for it. Its widths are the font's own.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug)]
pub struct Made {
    /// Its outlines are to be thickened by who fills them: see `Made::thicker`.
    pub is_bold: bool,
    pub is_slanted: bool,
}

impl Made {
    /// SkScalerContextRec::useStrokeForFakeBold: how wide a line there is along the outline of a text of a size.
    pub fn thicker(self, size: f32) -> f32 {
        let from = ((size - 9.0) / (36.0 - 9.0)).clamp(0.0, 1.0);
        let share = 1.0 / 24.0 + (1.0 / 32.0 - 1.0 / 24.0) * from;
        if self.is_bold { size * share } else { 0.0 }
    }
}

/// In font units. What stands below the baseline is negative.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Metrics {
    pub units_per_em: f32,
    pub ascent: f32,
    pub descent: f32,
    pub line_gap: f32,
    pub x_height: Option<f32>,
    pub cap_height: Option<f32>,
    /// How wide its characters are on the average, 0 where it does not say, and from the leftmost point of any glyph to the rightmost.
    pub average: f32,
    pub span: f32,
    /// What `OS/2` has for the ascent and the descent, whichever of both the lines go by.
    pub typographic: [f32; 2],
}

impl Face {
    /// The font at a place of a file, which is a plain sfnt: none where the bytes are no such.
    pub fn read(bytes: Arc<[u8]>, place: u16) -> Option<Face> {
        let bytes = match unpack::unpacked(&bytes) {
            Some(own) => own.into(),
            None => bytes,
        };
        let tables = Tables::read(bytes, place)?;
        let units_per_em = tables.get(b"head").u16(18)?;
        (16..=16384).contains(&units_per_em).then_some(())?;
        let characters = characters::chosen(tables.get(b"cmap"));
        let widths = tables.get(b"hhea").u16(34).unwrap_or(0);
        Some(Face {
            has_pictures: strikes::has(&tables),
            units_per_em,
            characters,
            widths,
            shapes: shape::Shapes::default(),
            drawings: Drawings::default(),
            place: Vec::new(),
            look: Look::of(&tables),
            made: Made::default(),
            tables,
        })
    }

    /// Whether it has pictures for glyphs, as a font of emoji does.
    pub fn has_pictures(&self) -> bool {
        self.has_pictures
    }

    /// Whether it is a variable font with this axis.
    pub fn has_axis(&self, tag: [u8; 4]) -> bool {
        variations::has(&self.tables, tag)
    }

    /// The font at these values of its axes, of which the last of a tag counts. An axis that is not among them is at its default.
    pub fn instance(&self, axes: &[([u8; 4], f32)]) -> Face {
        let own = Look::of(&self.tables);
        let at = |tag: [u8; 4]| variations::value(&self.tables, axes, tag);
        let is_slanted =
            at(*b"ital").is_some_and(|v| v >= 1.0) || at(*b"slnt").is_some_and(|v| v < 0.0);
        Face {
            place: variations::place(&self.tables, axes),
            shapes: self.shapes.elsewhere(),
            drawings: Drawings::default(),
            look: Look {
                weight: at(*b"wght").unwrap_or(own.weight),
                is_slanted: own.is_slanted || is_slanted,
            },
            ..self.clone()
        }
    }

    /// The same at the place that it has a name for, by its number from 1 on. 0 is the default place.
    pub fn named(&self, number: u32) -> Face {
        match variations::named(&self.tables, number) {
            Some(axes) => self.instance(&axes),
            None => self.clone(),
        }
    }

    pub fn look(&self) -> Look {
        self.look
    }

    /// The font with this made of it.
    pub fn with(&self, made: Made) -> Face {
        Face {
            made,
            ..self.clone()
        }
    }

    pub fn made(&self) -> Made {
        self.made
    }

    /// As FreeType chooses, and Skia after it: those of `hhea`, but the typographic ones where `OS/2` says so or `hhea` has none.
    pub fn metrics(&self) -> Metrics {
        let (head, os2) = (self.tables.get(b"hhea"), self.tables.get(b"OS/2"));
        let of = |table: Bytes<'_>, at: usize| {
            let get = |at| table.i16(at).map_or(0.0, f32::from);
            [get(at), get(at + 2), get(at + 4)]
        };
        let (own, typographic) = (of(head, 4), of(os2, 68));
        let asks = os2.u16(62).is_some_and(|selection| selection & 1 << 7 != 0);
        let is_none = own[0] == 0.0 && own[1] == 0.0;
        let [ascent, descent, line_gap] = match (asks || is_none, is_none) {
            (true, _) if typographic[0] != 0.0 || typographic[1] != 0.0 => typographic,
            (_, true) => {
                let windows = |at| os2.u16(at).map_or(0.0, f32::from);
                [windows(74), -windows(76), 0.0]
            }
            _ => own,
        };
        // What `MVAR` says of a measure at the place.
        let moved = |tag: &[u8; 4]| variations::measure(&self.tables, tag, &self.place);
        let is_new = os2.u16(0).is_some_and(|version| version >= 2);
        let height = |at: usize, tag: &[u8; 4]| {
            let height = is_new.then(|| os2.i16(at))??;
            (height != 0).then(|| f32::from(height) + moved(tag))
        };
        let side = |at| self.tables.get(b"head").i16(at).map_or(0.0, f32::from);
        Metrics {
            units_per_em: self.units_per_em.into(),
            // Some fonts have a sign wrong.
            ascent: (ascent + moved(b"hasc")).abs(),
            descent: -(descent + moved(b"hdsc")).abs(),
            line_gap: line_gap + moved(b"hlgp"),
            x_height: height(86, b"xhgt"),
            cap_height: height(88, b"cpht"),
            average: os2.i16(2).map_or(0.0, f32::from),
            span: side(40) - side(36),
            typographic: [typographic[0], typographic[1]],
        }
    }

    /// The glyph of a character, or none.
    pub fn glyph(&self, c: char) -> Option<u16> {
        let table = self.tables.get(b"cmap").from(self.characters?)?;
        characters::glyph(table, c.into())
    }

    /// How wide a glyph is, in font units: OpenType 1.9.1 hmtx, whose last width is that of all behind it.
    pub fn advance(&self, glyph: u16) -> f32 {
        let at = usize::from(glyph.min(self.widths.saturating_sub(1)));
        let width = self.tables.get(b"hmtx").u16(4 * at);
        let width = width.filter(|_| self.widths > 0).map_or(0, i32::from);
        let change = match self.place.is_empty() {
            true => 0,
            false => variations::width(&self.tables, glyph, &self.place)
                .unwrap_or_else(|| glyf::width_change(&self.tables, &self.place, glyph)),
        };
        width.saturating_add(change).max(0) as f32
    }

    /// What is painted for a glyph at a size in pixels. Chrome paints one of more than 256 pixels from its outline at 64, made larger.
    ///
    /// Residual. Not covered: a picture of a slanted text, which stands upright. The next diff builds: its map. Absence shows as: an emoji
    /// in an `em` that leans in Chrome.
    pub fn drawing(&self, glyph: u16, size: f32) -> Drawing {
        let of = (glyph, size.to_bits(), self.made.is_slanted);
        self.drawings.of(of, || self.made_drawing(glyph, size))
    }

    fn made_drawing(&self, glyph: u16, size: f32) -> Drawing {
        match self.own_drawing(glyph, size) {
            Drawing::Outline(pieces) if self.made.is_slanted => {
                // FontPlatformData::CreateSkFont: by a quarter.
                let lean = |[x, y]: [f32; 2]| [x - y / 4.0, y];
                let lean = |piece: Piece| match piece {
                    Piece::Move(to) => Piece::Move(lean(to)),
                    Piece::Line(to) => Piece::Line(lean(to)),
                    Piece::Quad(of) => Piece::Quad(of.map(lean)),
                    Piece::Cubic(of) => Piece::Cubic(of.map(lean)),
                    Piece::Close => Piece::Close,
                };
                Drawing::Outline(pieces.iter().copied().map(lean).collect())
            }
            own => own,
        }
    }

    fn own_drawing(&self, glyph: u16, size: f32) -> Drawing {
        let (units, place) = (self.units_per_em, &self.place);
        if self.has_pictures
            && let Some(picture) = strikes::picture(&self.tables, units, glyph, size)
        {
            return Drawing::Picture(picture);
        }
        if !self.tables.get(b"glyf").is_empty() {
            return glyf::draw(&self.tables, place, units, glyph, size);
        }
        cff::draw(&self.tables, place, units, glyph, size).unwrap_or(Drawing::Nothing)
    }

    /// Pixels for a font unit in 1/65536 of a 1/64, of a size cut to 1/64 of a pixel, as FreeType has it and skrifa after it.
    fn fixed_scale(&self, size: f32) -> i64 {
        let (size, whole) = (
            i64::from((size * 64.0) as i32),
            i64::from(self.units_per_em),
        );
        ((size << 16) + whole / 2) / whole
    }
}

impl Look {
    /// OpenType 1.9.1 OS/2 `usWeightClass` and `fsSelection`, or what `head` has of them.
    fn of(tables: &Tables) -> Look {
        let (os2, head) = (tables.get(b"OS/2"), tables.get(b"head"));
        let style = head.u16(44).unwrap_or(0);
        let usual = if style & 1 != 0 { 700 } else { 400 };
        let weight = os2.u16(4).filter(|weight| *weight > 0).unwrap_or(usual);
        // `ITALIC` and `OBLIQUE`.
        let is_slanted = os2
            .u16(62)
            .map_or(style & 2 != 0, |of| of & (1 | 1 << 9) != 0);
        Look {
            weight: f32::from(weight.min(1000)),
            is_slanted,
        }
    }
}
