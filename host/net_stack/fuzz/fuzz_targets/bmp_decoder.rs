//! The BMP reader over a file: its headers, its colours, its masks and its runs, as common/first_picture.rs reads them.

#![no_main]

use libfuzzer_sys::fuzz_target;

#[path = "../common/first_picture.rs"]
mod first_picture;

fuzz_target!(|data: &[u8]| {
    let _ = first_picture::read(data);
});
