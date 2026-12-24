//! Fonts written byte by byte, and one that is damaged at each of its bytes.

use crate::{Face, Feature, Run, Shaped};

fn words(words: &[u16]) -> Vec<u8> {
    words.iter().flat_map(|word| word.to_be_bytes()).collect()
}

/// A font of these tables beside those that each has: 1000 units an em, glyphs 1 to 3 for `A` to `C`, 500, 600 and 700 wide.
fn font(more: &[(&[u8; 4], Vec<u8>)]) -> Vec<u8> {
    let mut head = vec![0; 54];
    head[18..20].copy_from_slice(&1000_u16.to_be_bytes());
    let mut hhea = vec![0; 36];
    hhea[4..10].copy_from_slice(&words(&[800, -200_i16 as u16, 50]));
    hhea[34..36].copy_from_slice(&4_u16.to_be_bytes());
    let cmap = words(&[
        0,
        1,
        3,
        1,
        0,
        12, // One subtable, of Windows and Unicode.
        4,
        32,
        0,
        4,
        0,
        0,
        0,
        0x43,
        0xFFFF,
        0,
        0x41,
        0xFFFF,
        1_u16.wrapping_sub(0x41),
        1,
        0,
        0,
    ]);
    let hmtx = words(&[250, 0, 500, 0, 600, 0, 700, 0]);
    let mut tables: Vec<(&[u8; 4], Vec<u8>)> = vec![
        (b"head", head),
        (b"hhea", hhea),
        (b"cmap", cmap),
        (b"hmtx", hmtx),
    ];
    tables.extend(more.iter().cloned());
    let mut out = words(&[1, 0, tables.len() as u16, 0, 0, 0]);
    let mut at = 12 + 16 * tables.len();
    let mut bodies = Vec::new();
    for (tag, body) in tables {
        out.extend(tag);
        for number in [0, at as u32, body.len() as u32] {
            out.extend(number.to_be_bytes());
        }
        at += body.len();
        bodies.extend(body);
    }
    out.extend(bodies);
    out
}

/// `GPOS` with `kern` for the default script, whose one lookup has this subtable of pairs.
fn gpos(pairs: &[u16]) -> Vec<u8> {
    let kern = [u16::from_be_bytes(*b"ke"), u16::from_be_bytes(*b"rn")];
    let default = [u16::from_be_bytes(*b"DF"), u16::from_be_bytes(*b"LT")];
    let mut all = vec![1, 0, 10, 30, 44];
    // The scripts: one, whose default language has the feature 0.
    all.extend([1, default[0], default[1], 8, 4, 0, 0, 0xFFFF, 1, 0]);
    // The features: one, of the lookup 0.
    all.extend([1, kern[0], kern[1], 8, 0, 1, 0]);
    // The lookups: one of type 2 with one subtable.
    all.extend([1, 4, 2, 0, 1, 8]);
    all.extend(pairs);
    words(&all)
}

fn shape(font: Vec<u8>, text: &str, features: &[Feature]) -> Shaped {
    let face = Face::read(font.into(), 0).expect("a font");
    let units: Vec<u16> = text.encode_utf16().collect();
    face.shape(&Run {
        text: &units,
        range: 0..units.len(),
        size: 10.0,
        rounds: false,
        features,
    })
}

fn advances(shaped: &Shaped) -> Vec<f32> {
    let hundredths = |advance: f32| (advance * 100.0).round() / 100.0;
    shaped
        .glyphs
        .iter()
        .map(|glyph| hundredths(glyph.advance[0]))
        .collect()
}

#[test]
fn a_text_has_a_glyph_for_each_character() {
    let shaped = shape(font(&[]), "AB\u{1F600}C", &[]);
    let glyphs: Vec<(u16, u32)> = shaped.glyphs.iter().map(|g| (g.glyph, g.cluster)).collect();
    assert_eq!(glyphs, [(1, 0), (2, 1), (0, 2), (3, 4)]);
    assert_eq!(advances(&shaped), [5.0, 6.0, 2.5, 7.0]);
}

#[test]
fn glyphs_beside_each_other_are_kerned() {
    let minus = |units: i16| -units as u16;
    // Format 1: A before B 100 units nearer, and before C 50.
    let listed = gpos(&[
        1,
        12,
        4,
        0,
        1,
        18, // The coverage and one set.
        1,
        1,
        1, // A.
        2,
        2,
        minus(100),
        3,
        minus(50),
    ]);
    // Format 2: the class 1 is A before the class 1 of B and C.
    let classes = gpos(&[
        2,
        24,
        4,
        0,
        30,
        38,
        2,
        2,
        0,
        0,
        0,
        minus(80), // Four pairs of classes.
        1,
        1,
        1, // A.
        1,
        1,
        1,
        1, // A is of the class 1.
        1,
        2,
        2,
        1,
        1, // So are B and C, for the second.
    ]);
    for (table, expected) in [
        (listed, [4.0, 6.0, 4.5, 7.0]),
        (classes, [4.2, 6.0, 4.2, 7.0]),
    ] {
        let shaped = shape(font(&[(b"GPOS", table)]), "ABAC", &[]);
        assert_eq!(advances(&shaped), expected);
        let safe: Vec<bool> = shaped.glyphs.iter().map(|g| g.is_safe_to_break).collect();
        assert_eq!(safe, [true, false, true, false]);
    }
    // The older table, of one pair.
    let kern = words(&[0, 1, 0, 20, 1, 1, 6, 0, 0, 1, 2, minus(100)]);
    let of = || font(&[(b"kern", kern.clone())]);
    assert_eq!(advances(&shape(of(), "ABC", &[])), [4.0, 6.0, 7.0]);
    let off = Feature {
        tag: *b"kern",
        value: 0,
        range: 0..3,
    };
    assert_eq!(advances(&shape(of(), "ABC", &[off])), [5.0, 6.0, 7.0]);
}

/// Whatever a font's bytes are, it is read or refused, and a text of it has its glyphs.
#[test]
fn a_damaged_font_harms_nobody() {
    let table = gpos(&[
        2, 24, 4, 0, 30, 38, 2, 2, 0, 0, 0, 7, 1, 1, 1, 1, 1, 1, 1, 1, 2, 2, 1, 1,
    ]);
    let whole = font(&[(b"GPOS", table), (b"OS/2", vec![3; 96])]);
    let units: Vec<u16> = "ABAC".encode_utf16().collect();
    let run = Run {
        text: &units,
        range: 0..4,
        size: 10.0,
        rounds: false,
        features: &[],
    };
    let mut read = 0;
    let mut try_one = |bytes: Vec<u8>| {
        if let Some(face) = Face::read(bytes.into(), 0) {
            read += 1;
            face.metrics();
            assert_eq!(face.shape(&run).glyphs.len(), 4);
        }
    };
    for at in 0..whole.len() {
        for byte in [0, 1, 2, 0x7F, 0x80, 0xFF] {
            let mut damaged = whole.clone();
            damaged[at] = byte;
            try_one(damaged);
        }
        try_one(whole[..at].to_vec());
    }
    assert!(read > whole.len(), "most of them are fonts still");
}
