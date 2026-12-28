//! The AVIF reader and the AV1 decoder over a file: its boxes, the headers of its streams, their tiles, the filters behind them and
//! what makes them RGBA8, as common/first_picture.rs reads them.

#![no_main]

use libfuzzer_sys::fuzz_target;

#[path = "../common/first_picture.rs"]
mod first_picture;

fuzz_target!(|data: &[u8]| {
    let _ = first_picture::read(data);
});
