//! The face of the tests, for every family.

use fonts::{Face, Run};
use renderer_layout::lines::{Faces, Metrics, There};
use renderer_layout::style::TextStyle;
use renderer_layout::unit::LayoutUnit;

/// The one face of the cases, whose letters are squares.
pub struct Ahem(Face);

impl Ahem {
    pub fn read() -> Ahem {
        let bytes: &[u8] = include_bytes!("../Ahem.ttf");
        Ahem(Face::read(bytes.into(), 0).expect("a font"))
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
        let shaped = self.0.shape(&Run {
            text: units,
            range: 0..units.len(),
            size: style.font.size.get(),
            rounds: false,
            features: &[],
        });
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
}
