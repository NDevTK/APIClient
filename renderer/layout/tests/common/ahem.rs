//! The face of the tests, for every family.

use fonts::Face;
use fonts::shape::{Run, Script, Shaped};
use renderer_layout::lines::{Drawn, Faces, Metrics, Others, There, Units, is_nothing};
use renderer_layout::style::TextStyle;
use renderer_layout::unit::LayoutUnit;
use std::sync::Arc;

/// The one face of the cases, whose letters are squares.
pub struct Ahem(Arc<Face>);

impl Ahem {
    pub fn read() -> Ahem {
        let bytes: &[u8] = include_bytes!("../Ahem.ttf");
        Ahem(Arc::new(Face::read(bytes.into(), 0).expect("a font")))
    }

    fn shaped(&self, style: &TextStyle, text: &[u16], units: Units) -> Shaped {
        self.0.shape(&Run {
            text,
            range: units.range,
            size: style.font.size.get(),
            rounds: false,
            script: Script::of_code(b"Latn").expect("a script"),
            is_rtl: units.is_rtl,
            features: &[],
        })
    }
}

impl Faces for Ahem {
    fn there(&mut self, _: &TextStyle, _: &[u16]) -> There {
        There::Yes
    }

    fn metrics(&mut self, style: &TextStyle) -> Metrics {
        let own = self.0.metrics();
        let scale = style.font.size.get() / own.units_per_em;
        let whole = |units: f32| LayoutUnit::whole((units * scale).round() as i32);
        Metrics {
            ascent: whole(own.ascent),
            descent: whole(-own.descent),
            gap: whole(own.line_gap),
            x_height: own.x_height.expect("it says one") * scale,
            average: (own.average * scale).round(),
            span: (own.span * scale).round(),
        }
    }

    fn advances(
        &mut self,
        style: &TextStyle,
        text: &[u16],
        units: Units,
        to: &mut Vec<f32>,
    ) -> Others {
        let (start, first) = (to.len(), units.range.start);
        to.resize(start + units.range.len(), 0.0);
        let shaped = self.shaped(style, text, units);
        for glyph in shaped.glyphs {
            let at = glyph.cluster as usize;
            let is_space = text[at] == 0x20;
            let word = if is_space {
                style.word_spacing.get()
            } else {
                0.0
            };
            let space = match is_nothing(text[at]) {
                true => 0.0,
                false => style.letter_spacing.get(),
            };
            to[start + at - first] += glyph.advance[0] + space + word;
        }
        Vec::new()
    }

    fn glyphs(&mut self, style: &TextStyle, text: &[u16], units: Units) -> Vec<Drawn> {
        let mut advances = Vec::new();
        self.advances(style, text, units.clone(), &mut advances);
        let (start, is_rtl) = (units.range.start, units.is_rtl);
        let shaped = self.shaped(style, text, units);
        let glyphs = shaped.glyphs.iter().map(|glyph| {
            let at = glyph.cluster as usize - start;
            let before = match is_rtl {
                true => &advances[at + 1..],
                false => &advances[..at],
            };
            Drawn {
                face: self.0.clone(),
                glyph: glyph.glyph,
                unit: glyph.cluster,
                at: [before.iter().sum(), 0.0],
            }
        });
        glyphs.collect()
    }

    fn first(&mut self, _: &TextStyle) -> Option<Arc<Face>> {
        Some(self.0.clone())
    }
}
