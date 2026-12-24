//! The engine process's JPEG decoder over a file: its markers, tables and scans, its EXIF and its ICC profile, as
//! common/first_picture.rs reads it.

#![no_main]

use libfuzzer_sys::fuzz_target;

#[path = "../common/first_picture.rs"]
mod first_picture;

fuzz_target!(|data: &[u8]| {
    let _ = first_picture::read(data);
});
