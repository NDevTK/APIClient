//! The engine's edge to the decoders: core/image/image_host.h's calls, over bytes and pixels the engine holds. The engine process
//! answers them as host imports (host/engine/src/imports.rs), and a native engine is linked with them (host/images/native, engine/native_host.mjs's hostStaticLib).
//!
//! The engine is not trusted. A call that breaks the contract ends its process, and what a file holds is an answer.

use std::collections::HashMap;
use std::sync::Arc;

use crate::emoji;
use crate::glyph::{self, Asked, Drawn};
use crate::{Converter, Decode, End, Goal, Samples, Step};

/// ImageHostState, the first word of a step's answer.
pub const RESTS: u32 = 0;
pub const SIZED: u32 = 1;
pub const DONE: u32 = 2;
pub const INCOMPLETE: u32 = 3;
pub const CORRUPT: u32 = 4;

/// ImageHostStep's words: the state, the image's width, height and EXIF orientation (0 before they are known, and an orientation of 0
/// where the file states none), the work the step did not need, and the density-corrected width and height, 0 for none.
pub type Answer = [u32; 7];
/// ImageHostGlyph's words: the picture's place, left and top as i32, its width and height, and the work of making it.
pub type GlyphAnswer = [u32; 5];

/// The characters of a text a call of `emoji` is done at.
const SEGMENTED: usize = 4096;
/// The bytes of glyphs' pictures kept for the next time they are drawn. Past it all are let go, and what is drawn is made again.
const PICTURES_KEPT: usize = 16 << 20;

enum Held {
    Decode(Box<Decode>),
    Converter(Converter),
    Glyph(Arc<Drawn>),
}

/// What a glyph's picture is a function of: the engine's number for the font, and the rest of what was asked, the size by its bits.
type GlyphKey = (u32, u16, u32, u8, bool);

/// What an engine has begun and not ended, by the numbers it was given, which are from 1 on.
#[derive(Default)]
pub struct Edge {
    held: Vec<Option<Held>>,
    pictures: Option<HashMap<GlyphKey, Option<Arc<Drawn>>>>,
    pictured: usize,
}

impl Edge {
    pub const fn new() -> Edge {
        Edge {
            held: Vec::new(),
            pictures: None,
            pictured: 0,
        }
    }

    fn hold(&mut self, held: Held) -> u32 {
        let free = self.held.iter().position(Option::is_none);
        let at = free.unwrap_or_else(|| {
            self.held.push(None);
            self.held.len() - 1
        });
        self.held[at] = Some(held);
        u32::try_from(at + 1).expect("fewer decodes than u32 has numbers")
    }

    fn at(&mut self, id: u32) -> &mut Option<Held> {
        let at = (id as usize).checked_sub(1);
        at.and_then(|at| self.held.get_mut(at))
            .expect("a number the engine was given")
    }

    /// image_host_start.
    pub fn start(&mut self, bytes: &[u8], first_frame: bool) -> u32 {
        let goal = if first_frame {
            Goal::FirstFrame
        } else {
            Goal::Header
        };
        self.hold(Held::Decode(Box::new(Decode::new(bytes.into(), goal))))
    }

    /// image_host_step.
    pub fn step(&mut self, id: u32, work: u32, rgba: &mut [u8]) -> Answer {
        assert!(work > 0, "a step with no work to do");
        let Some(Held::Decode(decode)) = self.at(id) else {
            panic!("the engine stepped something that is no decode")
        };
        let mut left = work as usize;
        let state = match decode.step(&mut left, rgba) {
            Step::Rest => RESTS,
            Step::Sized => SIZED,
            Step::Ended(End::Done) => DONE,
            Step::Ended(End::Incomplete) => INCOMPLETE,
            Step::Ended(End::Corrupt(_)) => CORRUPT,
        };
        let image = decode.image().unwrap_or_default();
        let orientation = image.exif.orientation.map_or(0, u32::from);
        let shown = image.density_corrected.unwrap_or_default();
        [
            state,
            image.width,
            image.height,
            orientation,
            left as u32,
            shown.0,
            shown.1,
        ]
    }

    /// image_host_profile: `samples` is an ImageHostSamples. 0 for a profile that changes nothing.
    pub fn profile(&mut self, icc: &[u8], samples: u32) -> u32 {
        let samples = match samples {
            0 => Samples::Rgb,
            1 => Samples::Grey,
            2 => Samples::Cmyk,
            _ => panic!("the engine named samples of kind {samples}"),
        };
        Converter::new(icc, samples).map_or(0, |c| self.hold(Held::Converter(c)))
    }

    /// image_host_convert.
    pub fn convert(&mut self, id: u32, pixels: &mut [u8]) {
        match self.at(id) {
            Some(Held::Converter(c)) => c.convert(pixels),
            _ => panic!("the engine converted by something that is no profile"),
        }
    }

    /// image_host_glyph: `id` is the engine's number for the font and one font's alone. 0 for a glyph without a picture.
    pub fn glyph(&mut self, id: u32, font: &[u8], asked: Asked) -> (u32, GlyphAnswer) {
        assert!(asked.size > 0.0 && asked.size.is_finite() && asked.quarters < 4);
        let size = asked.size.to_bits();
        let key = (id, asked.glyph, size, asked.quarters, asked.slanted);
        let pictures = self.pictures.get_or_insert_default();
        if self.pictured > PICTURES_KEPT {
            pictures.clear();
            self.pictured = 0;
        }
        let picture = pictures.entry(key).or_insert_with(|| {
            let drawn = glyph::draw(font, asked).map(Arc::new);
            self.pictured += 64 + drawn.as_ref().map_or(0, |d| d.rgba.len());
            drawn
        });
        let Some(d) = picture.clone() else {
            return (0, [0; 5]);
        };
        let work = u32::try_from(d.work).unwrap_or(u32::MAX);
        let place = [d.left, d.top].map(i32::cast_unsigned);
        let answer = [place[0], place[1], d.width, d.height, work];
        (self.hold(Held::Glyph(d)), answer)
    }

    /// image_host_glyph_draw: the picture at `alpha` of 255, not premultiplied. Ends it.
    pub fn draw_glyph(&mut self, number: u32, alpha: u32, rgba: &mut [u8]) {
        let Some(Held::Glyph(drawn)) = self.at(number).take() else {
            panic!("the engine drew something that is no glyph")
        };
        assert!(alpha <= 255 && rgba.len() == drawn.rgba.len());
        let pixels = rgba.as_chunks_mut::<4>().0.iter_mut();
        for (to, from) in pixels.zip(drawn.rgba.as_chunks::<4>().0) {
            let a = u32::from(from[3]);
            let straight = |c: u8| ((u32::from(c) * 255 + a / 2) / a.max(1)).min(255) as u8;
            let a = (a * alpha + 127) / 255;
            *to = [
                straight(from[0]),
                straight(from[1]),
                straight(from[2]),
                a as u8,
            ];
        }
    }

    /// image_host_emoji, of the text whose `i`th character is `text(i)`.
    pub fn emoji(text: impl Fn(usize) -> Option<u32>, from: usize) -> Vec<u8> {
        emoji::segment(text, from, SEGMENTED)
    }

    /// image_host_end.
    pub fn end(&mut self, id: u32) {
        assert!(self.at(id).take().is_some(), "ended twice");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The words image_host.h spells are the ones read and written here.
    #[test]
    fn as_the_engine_declares() {
        let h = include_str!("../../../engine/host/browser/core/image/image_host.h");
        let words = |of: &str| {
            let body = &h[..h.find(of).expect(of)];
            let body = &body[body.rfind('{').expect("its start") + 1..];
            let code: Vec<&str> = body
                .split('\n')
                .map(|l| l.split("/*").next().expect("a line"))
                .collect();
            let code = code
                .join(" ")
                .replace("uint32_t", "")
                .replace("int32_t", "");
            code.split([',', ';', '}'])
                .map(|w| w.trim().to_owned())
                .filter(|w| !w.is_empty())
                .collect::<Vec<_>>()
        };
        let states = words(" ImageHostState;");
        let mut named = vec![String::new(); 5];
        for (value, name) in [
            (RESTS, "RESTS"),
            (SIZED, "SIZED"),
            (DONE, "DONE"),
            (INCOMPLETE, "INCOMPLETE"),
            (CORRUPT, "CORRUPT"),
        ] {
            named[value as usize] = format!("IMAGE_HOST_{name}");
        }
        assert_eq!(states, named);
        let step = words(" ImageHostStep;");
        let own = ["state", "width", "height", "orientation", "left"];
        let shown = ["density_corrected_width", "density_corrected_height"];
        assert_eq!(step, [&own[..], &shown[..]].concat());
        let glyph = words(" ImageHostGlyph;");
        assert_eq!(glyph, ["left", "top", "width", "height", "work"]);
        let kinds = words(" ImageHostEmoji;");
        assert_eq!(kinds.len(), 5);
        assert_eq!(kinds[4], format!("IMAGE_HOST_TOKEN = {:#x}", emoji::BEGINS));
        let samples = words(" ImageHostSamples;");
        assert_eq!(
            samples,
            ["IMAGE_HOST_RGB", "IMAGE_HOST_GREY", "IMAGE_HOST_CMYK"]
        );
    }

    /// A number ended is given again, and one never given is no decode.
    #[test]
    fn numbers() {
        let mut edge = Edge::new();
        assert_eq!((edge.start(b"", true), edge.start(b"x", false)), (1, 2));
        assert_eq!(edge.step(1, 1, &mut [])[0], INCOMPLETE);
        edge.end(1);
        assert_eq!(edge.start(b"", true), 1);
        assert_eq!(edge.profile(b"no profile", 0), 0);
    }
}
