//! The engine process's PNG decoder over a file, every frame of it: its chunks, its colour chunks, its datastream and its rows. The
//! file's first two bytes say how much work each step is given, and are no part of it.
//!
//! Nothing panics, and every step does something. A file's header and its first picture answer the same size, a decode by steps
//! answers what a whole one does, and a frame lies within the image. An image over PIXELS_MAX is not decoded: what a large one takes
//! is room and time, and no other path.

#![no_main]

use std::sync::Arc;
use std::task::Poll;

use apiclient_images::animation::Canvas;
use apiclient_images::{Decode, End, Goal, Image, Step, png};
use libfuzzer_sys::fuzz_target;

const PIXELS_MAX: u64 = 1 << 20;

/// How the decode ended, the size, and the picture, which is empty where the image is too large.
fn decode(file: &Arc<[u8]>, goal: Goal, work: usize) -> (Option<End>, Option<Image>, Vec<u8>) {
    let mut decode = Decode::new(file.clone(), goal);
    let mut rgba = Vec::new();
    loop {
        match decode.step(&mut { work }, &mut rgba) {
            Step::Rest => (),
            Step::Sized => {
                let image = decode.image().expect("a size");
                let pixels = u64::from(image.width) * u64::from(image.height);
                if pixels > PIXELS_MAX {
                    return (None, Some(image), rgba);
                }
                rgba.resize(pixels as usize * 4, 0);
            }
            Step::Ended(end) => return (Some(end), decode.image(), rgba),
        }
    }
}

fuzz_target!(|data: &[u8]| {
    let Some((work, file)) = data.split_first_chunk::<2>() else {
        return;
    };
    let work = 1 + usize::from(u16::from_le_bytes(*work));
    let file: Arc<[u8]> = file.into();
    let (header_end, header, _) = decode(&file, Goal::Header, work);
    let first = decode(&file, Goal::FirstFrame, work);
    assert_eq!(first.1, header);
    let Some(image) = header else {
        assert_eq!(first.0, header_end);
        return;
    };
    if first.0.is_none() {
        return;
    }
    let whole = decode(&file, Goal::FirstFrame, usize::MAX);
    assert!(
        first == whole,
        "by steps {:?}, whole {:?}",
        first.0,
        whole.0
    );
    let (width, height) = (image.width, image.height);
    let mut reader = png::Reader::new(file);
    let mut canvas = Canvas::new(width, height);
    let mut all = usize::MAX;
    assert!(matches!(reader.open(&mut all), Poll::Ready(Ok(i)) if i == image));
    let mut shown = None;
    while let Poll::Ready(Ok(frame)) = reader.next_frame(&mut all) {
        let p = frame.place;
        assert!(p.x + p.width <= width && p.y + p.height <= height, "{p:?}");
        let mut rgba = vec![0; p.width as usize * p.height as usize * 4];
        assert!(
            reader
                .draw(&mut all, &mut rgba, p.width as usize * 4)
                .is_ready()
        );
        let mut picture = canvas.draw(&frame, &rgba).to_vec();
        for conversion in reader.to_srgb() {
            conversion.convert(&mut picture);
        }
        shown.get_or_insert(picture);
    }
    if let Some(shown) = shown {
        assert!(shown == first.2, "the first picture, by the two ways to it");
    }
});
