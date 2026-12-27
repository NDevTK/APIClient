//! One font's bytes: how high its lines are, which glyphs a text has and how wide they are. It knows no machine's families and no CSS,
//! and it runs in a sandbox alone, since the bytes are a stranger's.
//!
//! Residual. Not covered: GSUB, and of GPOS all but pairs. The next diff builds: the shaping of OpenType Layout. Absence shows as: Arabic
//! letters that do not join, and a family of three that is three emoji.
#![forbid(unsafe_code)]

mod cff;
mod characters;
mod charstring;
mod drawing;
mod fixed;
mod glyf;
mod kerning;
mod strikes;
pub mod table;
#[cfg(test)]
mod tests;
mod unpack;
mod variations;

pub use drawing::{Drawing, Piece};
use std::ops::Range;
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
    kerning: kerning::Kerning,
    has_pictures: bool,
    /// Where on its axes it is taken, empty at the default place.
    place: Vec<i16>,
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

/// A text of one face, size, direction, script and language.
#[derive(Clone, Debug)]
pub struct Run<'a> {
    /// With what stands around the run, which its shape may go by.
    pub text: &'a [u16],
    pub range: Range<usize>,
    /// In pixels.
    pub size: f32,
    /// Whether advances are whole pixels.
    pub rounds: bool,
    pub features: &'a [Feature],
}

/// css-fonts-4 §6: a feature of the font and its value for some of the text.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Feature {
    pub tag: [u8; 4],
    pub value: u32,
    pub range: Range<usize>,
}

#[derive(Clone, Default, Debug)]
pub struct Shaped {
    /// In the order in which they are drawn.
    pub glyphs: Vec<Placed>,
    /// Lookups that were tried, by which the work is charged.
    pub work: u64,
}

/// A glyph, in pixels from the one before it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Placed {
    /// 0 where the font has none for the text.
    pub glyph: u16,
    /// The first unit of the text that it is of.
    pub cluster: u32,
    pub advance: [f32; 2],
    pub offset: [f32; 2],
    /// A run may be cut before it without another shape on either side.
    pub is_safe_to_break: bool,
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
        let kerning = kerning::Kerning::read(&tables);
        Some(Face {
            has_pictures: strikes::has(&tables),
            tables,
            units_per_em,
            characters,
            widths,
            kerning,
            place: Vec::new(),
        })
    }

    /// Whether it is a variable font with this axis.
    pub fn has_axis(&self, tag: [u8; 4]) -> bool {
        variations::has(&self.tables, tag)
    }

    /// The font at these values of its axes, of which the last of a tag counts. An axis that is not among them is at its default.
    pub fn instance(&self, axes: &[([u8; 4], f32)]) -> Face {
        Face {
            place: variations::place(&self.tables, axes),
            ..self.clone()
        }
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
    pub fn drawing(&self, glyph: u16, size: f32) -> Drawing {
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

    /// The glyphs of a text and their places.
    pub fn shape(&self, run: &Run<'_>) -> Shaped {
        let scale = run.size / f32::from(self.units_per_em);
        let fixed = self.fixed_scale(run.size);
        let units = &run.text[run.range.clone()];
        let mut shaped = Shaped::default();
        let mut at = run.range.start as u32;
        for c in char::decode_utf16(units.iter().copied()) {
            let (c, len) = match c {
                Ok(c) => (c, c.len_utf16() as u32),
                Err(_) => (char::REPLACEMENT_CHARACTER, 1),
            };
            let glyph = self.glyph(c).unwrap_or(0);
            let own = match self.has_pictures {
                true => strikes::advance(&self.tables, self.units_per_em, glyph, run.size),
                false => None,
            };
            let advance = own.unwrap_or_else(|| scaled(fixed, self.advance(glyph)));
            shaped.glyphs.push(Placed {
                glyph,
                cluster: at,
                advance: [if run.rounds { advance.round() } else { advance }, 0.0],
                offset: [0.0; 2],
                is_safe_to_break: true,
            });
            at += len;
        }
        let kerns = |feature: &Feature| feature.tag == *b"kern" && feature.value == 0;
        if !run.features.iter().any(kerns) {
            self.kerning.apply(&self.tables, &mut shaped, scale);
        }
        shaped
    }
}

/// A number of font units in pixels, by way of 1/65536 of one.
fn scaled(scale: i64, units: f32) -> f32 {
    ((scale * units as i64 + 32) >> 6) as f32 / 65536.0
}
