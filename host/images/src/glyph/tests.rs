use super::*;

/// The font of test_forced.c's `emojifont` document: glyph 2 red, green, blue and yellow and glyph 3 cyan, magenta, yellow and red
/// from the upper left, at 10 and at 20 pixels, advancing by 12 and by 22.
const PICS: &[u8] = include_bytes!("testdata/pics.ttf");

fn asked(glyph: u16, size: f32) -> Asked {
    Asked {
        face: 0,
        glyph,
        size,
        quarters: 0,
        slanted: false,
    }
}

/// As Chrome 159.0.8154.112 draws it.
#[test]
fn as_chrome() {
    let colors = [
        [0, 200, 200, 255],
        [200, 0, 200, 255],
        [255, 220, 0, 255],
        [255, 0, 0, 255],
    ];
    for (size, wide, place, side) in [
        (20.0, 22.0, (1, -16), 20),
        (10.0, 12.0, (1, -8), 10),
        (15.0, 16.5, (0, -12), 16),
        (40.0, 44.0, (2, -32), 40),
    ] {
        assert_eq!(advance(PICS, asked(3, size)), Some(wide));
        let d = draw(PICS, asked(3, size)).expect("a picture");
        assert_eq!((d.left, d.top), place, "{size}");
        assert_eq!(
            (d.width, d.rgba.len()),
            (side, d.width as usize * d.height as usize * 4)
        );
        let (w, h) = (d.width as usize, d.height as usize);
        let at = |x: usize, y: usize| d.rgba[4 * (y * w + x)..][..4].to_vec();
        let corners = [at(1, 0), at(w - 1, 0), at(1, h - 1), at(w - 1, h - 1)];
        assert_eq!(corners, colors, "{size}");
    }
}

/// A slant leaves a picture's corners empty, a pen between pixels moves it, and a glyph without one has none.
#[test]
fn placed() {
    let slanted = Asked {
        slanted: true,
        ..asked(2, 40.0)
    };
    let d = draw(PICS, slanted).expect("a picture");
    assert_eq!((d.left, d.top, d.width, d.height), (0, -32, 50, 40));
    assert_eq!((d.rgba[3], d.rgba[4 * 49 + 3]), (0, 255));
    let half = Asked {
        quarters: 2,
        ..asked(2, 20.0)
    };
    let d = draw(PICS, half).expect("a picture");
    assert_eq!((d.left, d.width), (1, 21));
    assert_eq!(draw(PICS, asked(1, 20.0)), None);
    assert_eq!(draw(PICS, asked(4, 20.0)), None);
    let second = Asked {
        face: 1,
        ..asked(2, 20.0)
    };
    assert_eq!(advance(PICS, second), None);
}

/// A font cut or damaged anywhere is an answer.
#[test]
fn damaged_anywhere() {
    for cut in 0..PICS.len() {
        draw(&PICS[..cut], asked(3, 13.0));
    }
    let mut font = PICS.to_vec();
    for at in 0..font.len() {
        for set in [0, 1, 0x7f, 0x80, 0xff] {
            let was = std::mem::replace(&mut font[at], set);
            advance(&font, asked(2, 13.0));
            draw(&font, asked(3, 13.0));
            font[at] = was;
        }
    }
}
