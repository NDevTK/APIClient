//! The reader of icons and cursors over a file: its directory, and the PNG files and bitmaps inside it, as common/first_picture.rs reads them.

#![no_main]

use libfuzzer_sys::fuzz_target;

#[path = "../common/first_picture.rs"]
mod first_picture;

fuzz_target!(|data: &[u8]| {
    let _ = first_picture::read(data);
});
