//! The face of the tests, for every family.

use fonts::Face;
use fonts::shape::{Run, Script, Shaped};
use renderer_layout::lines::{Drawn, Faces, Metrics, There};
use renderer_layout::style::TextStyle;
use renderer_layout::unit::LayoutUnit;
use std::ops::Range;
use std::sync::Arc;

/// The one face of the cases, whose letters are squares.
pub struct Ahem(Arc<Face>);

impl Ahem {
    pub fn read() -> Ahem {
        let bytes: &[u8] = include_bytes!("../Ahem.ttf");
        Ahem(Arc::new(Face::read(bytes.into(), 0).expect("a font")))
    }

    fn shaped(&self, style: &TextStyle, units: &[u16], range: Range<usize>) -> Shaped {
        self.0.shape(&Run {
            text: units,
            range,
            size: style.font.size.get(),
            rounds: false,
            script: Script::of_code(b"Latn").expect("a script"),
            is_rtl: false,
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

    fn advances(&mut self, style: &TextStyle, units: &[u16], to: &mut Vec<f32>) {
        let start = to.len();
        to.resize(start + units.len(), 0.0);
        let shaped = self.shaped(style, units, 0..units.len());
        for glyph in shaped.glyphs {
            let at = glyph.cluster as usize;
            let is_space = units[at] == 0x20;
            let word = if is_space {
                style.word_spacing.get()
            } else {
                0.0
            };
            to[start + at] += glyph.advance[0] + style.letter_spacing.get() + word;
        }
    }

    fn glyphs(&mut self, style: &TextStyle, units: &[u16], range: Range<usize>) -> Vec<Drawn> {
        let mut advances = Vec::new();
        self.advances(style, units, &mut advances);
        let start = range.start;
        let shaped = self.shaped(style, units, range);
        let glyphs = shaped.glyphs.iter().map(|glyph| {
            let before = start..glyph.cluster as usize;
            Drawn {
                face: self.0.clone(),
                glyph: glyph.glyph,
                at: [advances[before].iter().sum(), 0.0],
            }
        });
        glyphs.collect()
    }

    fn first(&mut self, _: &TextStyle) -> Option<Arc<Face>> {
        Some(self.0.clone())
    }
}
