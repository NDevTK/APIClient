//! The sign that an image is missing: Chromium's `broken_image.png`, as rows of red, green, blue and alpha.

use raster::image::Pixels;
use std::sync::{Arc, OnceLock};

pub const SIZE: [i32; 2] = [14, 16];
const ROWS: &[u8] = include_bytes!("broken_image.rgba");

pub fn sign() -> Arc<Pixels> {
    static SIGN: OnceLock<Arc<Pixels>> = OnceLock::new();
    let made = SIGN.get_or_init(|| {
        let (pixels, rest) = ROWS.as_chunks::<4>();
        debug_assert!(rest.is_empty(), "each pixel has four bytes");
        Arc::new(Pixels::of(SIZE, pixels.to_vec()))
    });
    made.clone()
}
