//! Fonts written byte by byte, and one that is damaged at each of its bytes.

use crate::Piece::{Close, Cubic, Line, Move, Quad};
use crate::shape::{Feature, Run, Shaped};
use crate::{Drawing, Face, Look, Made};
use unicode::character::Script;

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
        script: Script::of_code(b"Latn").expect("it is one"),
        is_rtl: false,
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
    assert_eq!(advances(&shape(of(), "ABC", &[])), [4.5, 5.5, 7.0]);
    let off = Feature {
        tag: *b"kern",
        value: 0,
        range: 0..3,
    };
    assert_eq!(advances(&shape(of(), "ABC", &[off])), [5.0, 6.0, 7.0]);
}

/// `loca` and `glyf` of these glyphs, the first being glyph 0.
fn glyphs(all: &[Vec<u8>]) -> [(&'static [u8; 4], Vec<u8>); 2] {
    let (mut loca, mut glyf) = (vec![0], Vec::new());
    for glyph in all {
        glyf.extend(glyph);
        glyf.resize(glyf.len().next_multiple_of(2), 0);
        loca.push(glyf.len() as u16 / 2);
    }
    [(b"loca", words(&loca)), (b"glyf", glyf)]
}

/// A glyph of one contour whose points are two bytes each, and that is `left` wide on its left as `hmtx` has it.
fn simple(points: &[(u8, i16, i16)]) -> Vec<u8> {
    let least = points.iter().map(|point| point.1).min().expect("a point");
    let mut all = words(&[1, least as u16, 0, 0, 0, points.len() as u16 - 1, 0]);
    all.extend(points.iter().map(|point| point.0));
    for axis in 0..2 {
        let mut last = 0;
        for point in points {
            let v = [point.1, point.2][axis];
            all.extend((v - last).to_be_bytes());
            last = v;
        }
    }
    all
}

fn drawing(tables: &[(&[u8; 4], Vec<u8>)], axes: &[([u8; 4], f32)], glyph: u16) -> Drawing {
    let face = Face::read(font(tables).into(), 0).expect("a font");
    // A pixel is a hundredth of an em, ten units.
    face.instance(axes).drawing(glyph, 100.0)
}

/// A triangle of which one side is bent, between two control points of which lies a point of the curve.
fn bent() -> Vec<u8> {
    simple(&[
        (1, 0, 0),
        (1, 400, 0),
        (0, 400, 200),
        (0, 200, 400),
        (1, 0, 400),
    ])
}

#[test]
fn a_contour_has_the_curves_of_its_points() {
    let tables = glyphs(&[vec![], bent()]);
    let expected = [
        Move([0.0, 0.0]),
        Line([40.0, 0.0]),
        Quad([[40.0, -20.0], [30.0, -30.0]]),
        Quad([[20.0, -40.0], [0.0, -40.0]]),
        Close,
    ];
    assert_eq!(drawing(&tables, &[], 1), Drawing::Outline(expected.into()));
    assert_eq!(drawing(&tables, &[], 0), Drawing::Nothing);
    assert_eq!(drawing(&tables, &[], 9), Drawing::Nothing);
    // Where no point is on the curve it begins between the first and the last.
    let round = simple(&[(0, 0, 0), (0, 200, 0), (0, 200, 200), (0, 0, 200)]);
    let Drawing::Outline(pieces) = drawing(&glyphs(&[vec![], round]), &[], 1) else {
        panic!("it has an outline");
    };
    assert_eq!(
        pieces[..2],
        [Move([0.0, -10.0]), Quad([[0.0, 0.0], [10.0, 0.0]])]
    );
    assert_eq!(pieces.len(), 6);
}

#[test]
fn a_glyph_is_made_of_others() {
    let line = simple(&[(1, 0, 0), (1, 100, 0), (1, 0, 100)]);
    let half = 0x2000;
    // Glyph 1 twice: half as large and moved, and with its second point put on the first glyph's third.
    let two = words(&[0xFFFF, 0, 0, 0, 0, 0x2B, 1, 300, 50, half, 0, 1, 0x0201]);
    // A glyph that is made of itself is none.
    let own = words(&[0xFFFF, 0, 0, 0, 0, 2, 3, 0]);
    let tables = glyphs(&[vec![], line, two, own]);
    let expected = [
        Move([30.0, -5.0]),
        Line([35.0, -5.0]),
        Line([30.0, -10.0]),
        Close,
        Move([20.0, -10.0]),
        Line([30.0, -10.0]),
        Line([20.0, -20.0]),
        Close,
    ];
    assert_eq!(drawing(&tables, &[], 2), Drawing::Outline(expected.into()));
    assert_eq!(drawing(&tables, &[], 3), Drawing::Nothing);
}

/// One axis, `wght` from 100 to 900 with 400 between, and a name for 650.
fn fvar() -> Vec<u8> {
    let mut all = words(&[1, 0, 16, 2, 1, 20, 1, 8]);
    all.extend(b"wght");
    for value in [100, 400, 900, 0] {
        all.extend(words(&[value, 0]));
    }
    all.extend(words(&[256, 0, 650, 0]));
    all
}

/// `gvar` in which glyph 1 has one tuple at the end of the axis, with these packed points and changes.
fn gvar(changes: &[u8]) -> Vec<u8> {
    let mut data = words(&[1, 10, changes.len() as u16, 0xA000, 0x4000]);
    data.extend(changes);
    data.resize(data.len().next_multiple_of(2), 0);
    let end = data.len() as u16 / 2;
    let mut all = words(&[1, 0, 1, 0, 0, 0, 2, 0, 0, 26, 0, 0, end]);
    all.extend(data);
    all
}

#[test]
fn a_place_of_an_axis_moves_the_points() {
    let square = simple(&[(1, 0, 0), (1, 200, 0), (1, 200, 200), (1, 0, 200)]);
    let [loca, glyf] = glyphs(&[vec![], square]);
    // The points 1 and 2 go 100 units to the right, and those between and behind them stay with the first; the width grows by 60.
    let changes = [4, 3, 0, 1, 1, 3, 0x03, 0, 100, 100, 60, 0x83];
    let tables = [(b"fvar", fvar()), (b"gvar", gvar(&changes)), loca, glyf];
    let square = |right: f32| {
        let pieces = [
            Move([0.0, 0.0]),
            Line([right, 0.0]),
            Line([right, -20.0]),
            Line([0.0, -20.0]),
            Close,
        ];
        Drawing::Outline(pieces.into())
    };
    for (weight, right, width) in [
        (400.0, 20.0, 500.0),
        (650.0, 25.0, 530.0),
        (2000.0, 30.0, 560.0),
    ] {
        let axes = [(*b"wght", weight)];
        assert_eq!(drawing(&tables, &axes, 1), square(right), "{weight}");
        let face = Face::read(font(&tables).into(), 0).expect("a font");
        assert_eq!(face.instance(&axes).advance(1), width, "{weight}");
        assert!(face.has_axis(*b"wght") && !face.has_axis(*b"opsz"));
    }
    let face = Face::read(font(&tables).into(), 0).expect("a font");
    let of = |number| {
        (
            face.named(number).advance(1),
            face.named(number).look().weight,
        )
    };
    assert_eq!(
        [0, 1, 2].map(of),
        [(500.0, 400.0), (530.0, 650.0), (500.0, 400.0)]
    );
}

/// Of a font that is light and upright.
#[test]
fn a_font_is_made_bold_and_slanted() {
    let square = simple(&[(1, 0, 0), (1, 200, 0), (1, 200, 200), (1, 0, 200)]);
    let [loca, glyf] = glyphs(&[vec![], square]);
    let face = Face::read(font(&[loca, glyf]).into(), 0).expect("a font");
    let look = Look {
        weight: 400.0,
        is_slanted: false,
    };
    assert_eq!(face.look(), look);
    let made = Made {
        is_bold: true,
        is_slanted: true,
    };
    let leans = [
        Move([0.0, 0.0]),
        Line([20.0, 0.0]),
        Line([25.0, -20.0]),
        Line([5.0, -20.0]),
        Close,
    ];
    let face = face.with(made);
    assert_eq!(face.drawing(1, 100.0), Drawing::Outline(leans.into()));
    assert_eq!(face.advance(1), 500.0);
    assert_eq!(
        [4.5, 9.0, 36.0, 72.0].map(|size| made.thicker(size)),
        [0.1875, 0.375, 1.125, 2.25]
    );
    assert_eq!(Made::default().thicker(9.0), 0.0);
}

/// `CFF ` whose glyph 1 has this program, with one subroutine.
fn cff(program: &[u8], subroutine: &[u8]) -> Vec<u8> {
    let index = |pieces: &[&[u8]]| {
        let mut all = words(&[pieces.len() as u16]);
        if !pieces.is_empty() {
            all.push(1);
            let mut at = 1;
            all.push(at);
            for piece in pieces {
                at += piece.len() as u8;
                all.push(at);
            }
            pieces.iter().for_each(|piece| all.extend(*piece));
        }
        all
    };
    let whole = |v: u16| [28, (v >> 8) as u8, v as u8];
    let programs = index(&[&[14], program]);
    let dictionary = |at: u16| [&whole(at)[..], &[17]].concat();
    let before = |at: u16| {
        let names = index(&[b"a"]);
        let tops = index(&[&dictionary(at)]);
        [
            vec![1, 0, 4, 1],
            names,
            tops,
            index(&[]),
            index(&[subroutine]),
        ]
        .concat()
    };
    let at = before(0).len() as u16;
    [before(at), programs].concat()
}

#[test]
fn a_program_draws_a_glyph() {
    let v = |v: i32| (v + 139) as u8;
    // 100 100 rmoveto, 100 0 100 50 0 50 rrcurveto of the subroutine, -50 hlineto and a line that goes nowhere.
    let program = [v(100), v(100), 21, v(-107), 29, v(-50), 6, v(0), 6, 14];
    let subroutine = [v(100), v(0), v(100), v(50), v(0), v(50), 8, 11];
    let table = (b"CFF ", cff(&program, &subroutine));
    let expected = [
        Move([10.0, -10.0]),
        Cubic([[20.0, -10.0], [30.0, -15.0], [30.0, -20.0]]),
        Line([25.0, -20.0]),
        Close,
    ];
    assert_eq!(drawing(&[table], &[], 1), Drawing::Outline(expected.into()));
    // A subroutine that calls itself draws nothing.
    let table = (b"CFF ", cff(&[v(-107), 29, 14], &[v(-107), 29]));
    assert_eq!(drawing(&[table], &[], 1), Drawing::Nothing);
}

/// Squares of four colours: CBLC and CBDT with a strike of 10 and one of 20 pixels, whose glyphs 2 and 3 are as wide.
const PICTURES: &[u8] = include_bytes!("tests/pictures.ttf");

/// Where Chrome 159 has a picture, and how far the next glyph is from it.
#[test]
fn a_picture_is_that_of_the_nearest_larger_size() {
    let face = Face::read(PICTURES.into(), 0).expect("a font");
    for (size, own, advance, sides) in [
        (20.0, 20, 22.0, [1.0, -16.0, 21.0, 4.0]),
        (10.0, 10, 12.0, [1.0, -8.0, 11.0, 2.0]),
        (15.0, 20, 16.5, [0.75, -12.0, 15.75, 3.0]),
        (40.0, 20, 44.0, [2.0, -32.0, 42.0, 8.0]),
    ] {
        let Drawing::Picture(picture) = face.drawing(3, size) else {
            panic!("it has one of {size}");
        };
        assert_eq!(picture.sides([own; 2]), sides);
        assert!(picture.png().starts_with(b"\x89PNG"));
        let found = crate::strikes::advance(&face.tables, face.units_per_em, 3, size);
        assert_eq!(found, Some(advance));
    }
    assert_eq!(face.drawing(1, 20.0), Drawing::Nothing);
}

#[test]
fn a_damaged_picture_harms_nobody() {
    let read = |bytes: &[u8]| {
        let Some(face) = Face::read(bytes.to_vec().into(), 0) else {
            return;
        };
        for glyph in 0..5 {
            if let Drawing::Picture(picture) = face.drawing(glyph, 13.0) {
                picture.png();
            }
        }
    };
    for end in 0..PICTURES.len() {
        read(&PICTURES[..end]);
    }
    let mut font = PICTURES.to_vec();
    for at in 0..font.len() {
        for byte in [0, 1, 0x7F, 0x80, 0xFF] {
            let was = std::mem::replace(&mut font[at], byte);
            read(&font);
            font[at] = was;
        }
    }
}

/// Whatever a font's bytes are, it is read or refused, and a text of it has its glyphs.
#[test]
fn a_damaged_font_harms_nobody() {
    let table = gpos(&[
        2, 24, 4, 0, 30, 38, 2, 2, 0, 0, 0, 7, 1, 1, 1, 1, 1, 1, 1, 1, 2, 2, 1, 1,
    ]);
    let two = words(&[0xFFFF, 0, 0, 0, 0, 0x2B, 1, 300, 50, 0x2000, 0, 1, 0x0201]);
    let [loca, glyf] = glyphs(&[vec![], bent(), two]);
    let changes = [4, 3, 0, 1, 1, 3, 0x03, 0, 100, 100, 60, 0x83];
    let program = [21, 239, 8, 32, 29, 14];
    let more = [
        (b"GPOS", table),
        (b"OS/2", vec![3; 96]),
        (b"fvar", fvar()),
        (b"gvar", gvar(&changes)),
        loca,
        glyf,
    ];
    let whole = font(&more);
    let programs = font(&[(b"CFF ", cff(&program, &[32, 10, 16, 1, 14]))]);
    let units: Vec<u16> = "ABAC".encode_utf16().collect();
    let run = Run {
        text: &units,
        range: 0..4,
        size: 10.0,
        rounds: false,
        script: Script::of_code(b"Latn").expect("it is one"),
        is_rtl: false,
        features: &[],
    };
    let mut read = 0;
    let mut try_one = |bytes: Vec<u8>| {
        if let Some(face) = Face::read(bytes.into(), 0) {
            read += 1;
            face.metrics();
            let face = face.instance(&[(*b"wght", 700.0)]);
            (0..4).for_each(|glyph| drop(face.drawing(glyph, 30.0)));
            face.shape(&run);
        }
    };
    for whole in [whole, programs] {
        for at in 0..whole.len() {
            for byte in [0, 1, 2, 0x7F, 0x80, 0xFF] {
                let mut damaged = whole.clone();
                damaged[at] = byte;
                try_one(damaged);
            }
            try_one(whole[..at].to_vec());
        }
    }
    assert!(read > 5000, "most of them are fonts still");
}
