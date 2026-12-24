//! Lays out each page of `cases/` and expects each element where Chrome had it: `places.mjs --cases` asked it.

mod common;

use fonts::{Face, Run};
use renderer_layout::lines::{Faces, Metrics};
use renderer_layout::style::TextStyle;
use renderer_layout::unit::LayoutUnit;

/// The one face of the cases, whose letters are squares.
struct Ahem(Face);

impl Faces for Ahem {
    fn metrics(&mut self, style: &TextStyle) -> Metrics {
        let own = self.0.metrics();
        let scale = style.font.size.get() / own.units_per_em;
        let whole = |units: f32| LayoutUnit::whole((units * scale).round() as i32);
        Metrics {
            ascent: whole(own.ascent),
            descent: whole(-own.descent),
            gap: whole(own.line_gap),
            x_height: own.x_height.expect("it says one") * scale,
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

fn check(name: &str, html: &str, expected: &str) {
    let css = html.split("<style>").nth(1).expect("a sheet");
    let css = css.split("</style>").next().expect("a part");
    let font: &[u8] = include_bytes!("Ahem.ttf");
    let mut faces = Ahem(Face::read(font.into(), 0).expect("a font"));
    let expected: Vec<&str> = expected.lines().skip(1).collect();
    for piece in [1000, 1] {
        let found = common::places(html, css, &mut faces, piece);
        assert!(found.gaps.is_empty(), "{name}: {:?}", found.gaps);
        assert_eq!(found.lines.len(), expected.len(), "elements of {name}");
        let wrong = expected.iter().zip(&found.lines).enumerate();
        let wrong = wrong.filter(|(_, (theirs, ours))| theirs != ours);
        let wrong = wrong.map(|(i, (theirs, ours))| format!("{i}: {ours}\n  not {theirs}\n"));
        let wrong: String = wrong.collect();
        assert!(wrong.is_empty(), "{name}:\n{wrong}");
    }
}

macro_rules! cases {
    ($($name:ident,)*) => { $(
        #[test]
        fn $name() {
            let name = stringify!($name);
            check(name, include_str!(concat!("cases/", stringify!($name), ".html")), include_str!(concat!("cases/", stringify!($name), ".txt")));
        }
    )* };
}

cases! {
    aligned,
    lines,
    margins,
    sizes,
}
