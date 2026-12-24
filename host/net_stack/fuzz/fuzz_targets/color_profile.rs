//! The engine process's ICC profile reader and its conversion to sRGB. The first byte says what the samples are; the rest is the
//! profile. Sixty-four pixels of set samples are converted by it.
//!
//! Nothing panics, and the alpha is kept, but under a table of four channels, which makes every pixel opaque.

#![no_main]

use apiclient_images::{Converter, Samples};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let Some((flags, icc)) = data.split_first() else {
        return;
    };
    let of = [Samples::Rgb, Samples::Grey, Samples::Cmyk][usize::from(flags % 3)];
    let grey = of == Samples::Grey;
    let samples: Vec<u8> = (0..64u32)
        .flat_map(|i| {
            let v = (i * 4 + i / 16) as u8;
            let other = |k: u32| if grey { v } else { (i * k * 37) as u8 };
            [v, other(1), other(3), (i * 5) as u8]
        })
        .collect();
    let mut rgba = samples.clone();
    let Some(converter) = Converter::new(icc, of) else {
        return;
    };
    converter.convert(&mut rgba);
    let mut alphas = rgba.chunks(4).map(|p| p[3]);
    let kept = alphas.clone().eq(samples.chunks(4).map(|p| p[3]));
    assert!(kept || alphas.all(|a| a == 255), "an alpha was changed");
});
