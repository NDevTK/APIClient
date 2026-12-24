//! The engine process's reader of a colour font's pictures, and their drawing at a size. The first bytes ask: the glyph, the size, and
//! the pen's place; the rest is the font.

#![no_main]

use apiclient_images::glyph::{Asked, advance, draw};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let Some(([glyph, size, place], font)) = data.split_first_chunk() else {
        return;
    };
    let size = f32::from(*size) * 0.77 + 0.5;
    let asked = Asked::of(0, u32::from(*glyph), size, u32::from(place % 8));
    let wide = advance(font, asked);
    if let Some(d) = draw(font, asked) {
        assert_eq!(d.rgba.len(), d.width as usize * d.height as usize * 4);
        assert!(d.rgba.chunks(4).all(|p| p[..3].iter().all(|c| *c <= p[3])));
        assert!(wide.is_none_or(|w| w >= 0.0));
    }
});
