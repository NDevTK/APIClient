//! The pictures a colour font has of its glyphs, drawn at a size: what Skia's Fontations scaler (SkTypeface_fontations.cpp and its
//! bitmap.rs, in Chrome 159.0.8154.112) makes of the PNG pictures in OpenType's 'sbix', or in 'CBLC' and 'CBDT'. A font is bytes of a
//! page's, so whatever they are is an answer.
//!
//! Named residual. Not covered: the glyphs 'COLR' and 'SVG ' draw, and the grey bitmaps of 'EBLC' and 'CBLC'. Next diff builds:
//! 'COLR' version 0, filled outlines over one another. Absence shows as: an emoji of a font with 'COLR' in the text's own colour.

mod embedded;
mod sample;

use crate::{End, Goal, Step};
use embedded::Embedded;
use sample::Placed;

/// What is asked of a font: its glyph, by the face's place in the file.
#[derive(Clone, Copy, Debug)]
pub struct Asked {
    pub face: u32,
    pub glyph: u16,
    /// The text size in pixels, more than 0.
    pub size: f32,
    /// Where between two pixels the pen stands, in quarters of one, which is how finely Skia tells places apart.
    pub quarters: u8,
    /// Leant as Blink leans a face for an italic it has not (SK_Scalar1 / 4).
    pub slanted: bool,
}

impl Asked {
    /// As image_host.h's calls state it: `place` holds the quarters, and 4 for a slant.
    pub fn of(face: u32, glyph: u32, size: f32, place: u32) -> Asked {
        assert!(place < 8, "a pen's place of {place}");
        Asked {
            face,
            glyph: u16::try_from(glyph).expect("OpenType's glyphs are 16 bits"),
            size,
            quarters: (place & 3) as u8,
            slanted: place & 4 != 0,
        }
    }

    /// At the size Blink gives Skia, a whole number of hundredths (FontDescription::EffectiveFontSize).
    fn rounded(self) -> Asked {
        let size = (self.size * 100.0).floor() / 100.0;
        Asked { size, ..self }
    }
}

/// A glyph's picture. `left` and `top` are its place from the pen's whole pixel on the baseline, down and right.
#[derive(Clone, Debug, PartialEq)]
pub struct Drawn {
    pub left: i32,
    pub top: i32,
    pub width: u32,
    pub height: u32,
    /// `width * height * 4` bytes, premultiplied.
    pub rgba: Vec<u8>,
    /// The bytes read and made, a function of the font and what was asked.
    pub work: usize,
}

/// The advance of a glyph the font has a picture of, in pixels. Its strike states it for the strike's size, which another size
/// scales; 'sbix' states none, and None is 'hmtx's to answer.
pub fn advance(font: &[u8], asked: Asked) -> Option<f32> {
    let asked = asked.rounded();
    let found = embedded::find(font, asked)?;
    Some(found.advance? * (asked.size / found.ppem))
}

/// None where the font has no picture of the glyph, or one that is no PNG with a size and leaves no pixel.
pub fn draw(font: &[u8], asked: Asked) -> Option<Drawn> {
    let asked = asked.rounded();
    let found = embedded::find(font, asked)?;
    let (natural, rgba) = decode(&found)?;
    let placed = Placed::new(&found, asked, natural)?;
    let mut drawn = Drawn {
        left: placed.left,
        top: placed.top,
        width: placed.width,
        height: placed.height,
        rgba: zeroed(placed.width, placed.height)?,
        work: found.png.len() + rgba.len(),
    };
    drawn.work += drawn.rgba.len();
    placed.draw(natural, rgba, &mut drawn.rgba);
    Some(drawn)
}

fn zeroed(width: u32, height: u32) -> Option<Vec<u8>> {
    if !crate::size_fits(width, height) {
        return None;
    }
    let len = width as usize * height as usize * 4;
    let mut to = Vec::new();
    to.try_reserve_exact(len).ok()?;
    to.resize(len, 0);
    Some(to)
}

/// A strike's PNG as its size and premultiplied pixels. One cut or damaged has the rows drawn before that.
fn decode(found: &Embedded) -> Option<((u32, u32), Vec<u8>)> {
    let mut decode = crate::Decode::new(found.png.into(), Goal::FirstFrame);
    let mut rgba = Vec::new();
    loop {
        match decode.step(&mut { usize::MAX }, &mut rgba) {
            Step::Rest => (),
            Step::Sized => {
                let image = decode.image().expect("a size that was answered");
                rgba = zeroed(image.width, image.height)?;
            }
            Step::Ended(End::Corrupt(_) | End::Incomplete) if rgba.is_empty() => return None,
            Step::Ended(_) => break,
        }
    }
    for p in rgba.as_chunks_mut::<4>().0 {
        let a = u32::from(p[3]);
        for c in &mut p[..3] {
            /* SkMulDiv255Round. */
            let product = u32::from(*c) * a + 128;
            *c = ((product + (product >> 8)) >> 8) as u8;
        }
    }
    let image = decode.image()?;
    Some(((image.width, image.height), rgba))
}

#[cfg(test)]
mod tests;
