//! The reader of JPEG XL over a file: its boxes, the headers of all frames, and the sections of those up to the first that is shown, as
//! common/first_picture.rs reads them.

#![no_main]

use libfuzzer_sys::fuzz_target;

#[path = "../common/first_picture.rs"]
mod first_picture;

fuzz_target!(|data: &[u8]| {
    let _ = first_picture::read(data);
});
