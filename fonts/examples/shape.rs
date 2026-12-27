//! Shapes the lines of its input, for comparison with HarfBuzz: `../tests/shapes.py`. A line has the path of a font, its place in the file,
//! a size, a script, `ltr` or `rtl`, the features with their values, and the text as hexadecimal code points. The answer is the glyphs with
//! their clusters, advances and offsets in 1/65536 of a pixel, y growing upwards.

use fonts::Face;
use fonts::shape::{Feature, Run};
use std::collections::HashMap;
use std::fmt::Write;
use std::io::BufRead;
use unicode::character::Script;

fn main() {
    let mut faces: HashMap<(String, u16), Face> = HashMap::new();
    let mut out = String::new();
    for line in std::io::stdin().lock().lines() {
        let line = line.expect("a line");
        let parts: Vec<&str> = line.split('\t').collect();
        let [path, place, size, script, direction, features, text] = parts[..] else {
            panic!("a line of seven parts: {line}");
        };
        let place = place.parse().expect("a number");
        let face = faces.entry((path.to_owned(), place)).or_insert_with(|| {
            let bytes = std::fs::read(path).expect("a font");
            Face::read(bytes.into(), place).expect("a font")
        });
        let characters = text
            .split(' ')
            .map(|c| char::from_u32(u32::from_str_radix(c, 16).expect("a code point")));
        let text: String = characters.map(|c| c.expect("a character")).collect();
        let units: Vec<u16> = text.encode_utf16().collect();
        let feature = |of: &str| {
            let (tag, value) = of.split_once('=').expect("a value");
            Feature {
                tag: *tag.as_bytes().first_chunk().expect("four letters"),
                value: value.parse().expect("a number"),
                range: 0..units.len(),
            }
        };
        let of = features.split(',').filter(|of| !of.is_empty());
        let shaped = face.shape(&Run {
            text: &units,
            range: 0..units.len(),
            size: size.parse().expect("a number"),
            rounds: false,
            script: Script::of_code(script.as_bytes().first_chunk().expect("four letters"))
                .expect("a script"),
            is_rtl: direction == "rtl",
            features: &of.map(feature).collect::<Vec<_>>(),
        });
        let whole = |v: f32| (v * 65536.0) as i32;
        for of in &shaped.glyphs {
            let [x, y] = of.offset.map(whole);
            write!(
                out,
                "{}={}@{x},{}+{} ",
                of.glyph,
                of.cluster,
                -y,
                whole(of.advance[0])
            )
            .expect("memory");
        }
        out.push('\n');
    }
    print!("{out}");
}
