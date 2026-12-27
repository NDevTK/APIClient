//! Texts in the product's own fonts, shaped as HarfBuzz 15.0.0 has them (shapes.py), and in one whose tables are damaged.

use fonts::Face;
use fonts::shape::{Feature, Run};
use unicode::character::Script;

const LIBERATION: &[u8] = include_bytes!("../../host/src/lettering/liberation_sans.ttf");
const DEJAVU: &[u8] = include_bytes!("../../host/src/lettering/dejavu_sans_mono.ttf");

fn script(code: &str) -> Script {
    let code = code.as_bytes().first_chunk().expect("four letters");
    Script::of_code(code).expect("a script")
}

/// At a size at which a font unit is a pixel.
fn shaped(face: &Face, code: &str, is_rtl: bool, features: &[Feature], text: &str) -> String {
    let units: Vec<u16> = text.encode_utf16().collect();
    let run = Run {
        text: &units,
        range: 0..units.len(),
        size: face.metrics().units_per_em,
        rounds: false,
        script: script(code),
        is_rtl,
        features,
    };
    let whole = face.shape(&run);
    // However little it does at a time, it comes to the same.
    let mut shaping = face.shaping(&run);
    let piecewise = loop {
        if let Some(shaped) = shaping.step(face, 1) {
            break shaped;
        }
    };
    assert_eq!(whole.glyphs, piecewise.glyphs, "{text:?}");
    let glyphs = whole.glyphs.iter().map(|of| {
        let ([x, y], advance) = (of.offset, of.advance[0]);
        format!("{}={}@{x},{}+{advance}", of.glyph, of.cluster, 0.0 - y)
    });
    glyphs.collect::<Vec<_>>().join(" ")
}

#[test]
fn texts_are_shaped_as_harfbuzz_has_them() {
    let faces = [LIBERATION, DEJAVU].map(|bytes| Face::read(bytes.into(), 0).expect("a font"));
    let mut wrong = Vec::new();
    for line in include_str!("shapes.txt").lines() {
        let parts: Vec<&str> = line.split('\t').collect();
        let [name, code, direction, features, text, expected] = parts[..] else {
            panic!("a line of six parts: {line}");
        };
        let face = &faces[usize::from(name.starts_with("dejavu"))];
        let feature = |of: &str| {
            let (tag, value) = of.split_once('=').expect("a value");
            Feature {
                tag: *tag.as_bytes().first_chunk().expect("four letters"),
                value: value.parse().expect("a number"),
                range: 0..usize::MAX,
            }
        };
        let of = features.split(',').filter(|of| !of.is_empty());
        let features: Vec<Feature> = of.map(feature).collect();
        let c = |c: &str| char::from_u32(u32::from_str_radix(c, 16).expect("a number"));
        let text: String = text
            .split(' ')
            .map(|of| c(of).expect("a character"))
            .collect();
        let found = shaped(face, code, direction == "rtl", &features, &text);
        if found != expected {
            wrong.push(format!(
                "{code} {direction} {text:?}\n  {found}\n  not {expected}"
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// What a page's font has in the tables that shape its texts is a stranger's.
#[test]
fn damaged_tables_harm_nobody() {
    let tables = u16::from_be_bytes([DEJAVU[4], DEJAVU[5]]);
    let row = |i: u16| &DEJAVU[12 + 16 * usize::from(i)..][..16];
    let number = |of: &[u8]| u32::from_be_bytes(*of.first_chunk().expect("four bytes")) as usize;
    let mut seed = 1_u64;
    let mut next = |most: usize| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        (seed >> 33) as usize % most
    };
    for row in (0..tables).map(row) {
        if ![b"GSUB", b"GPOS", b"GDEF"]
            .iter()
            .any(|tag| row.starts_with(*tag))
        {
            continue;
        }
        let (start, len) = (number(&row[8..]), number(&row[12..]));
        for _ in 0..200 {
            let mut font = DEJAVU.to_vec();
            for _ in 0..8 {
                // Most of what leads further stands at the beginning.
                let within = if next(2) == 0 { len.min(200) } else { len };
                font[start + next(within)] = next(256) as u8;
            }
            let face = Face::read(font.into(), 0).expect("its other tables are whole");
            for (code, is_rtl, text) in [
                ("Arab", true, "لا\u{651}\u{64E} بيت (1)"),
                ("Latn", false, "fi e\u{301}\u{323} 1\u{2044}2"),
            ] {
                shaped(&face, code, is_rtl, &[], text);
            }
        }
    }
}
