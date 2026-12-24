//! The engine process's PNG decoder over a file, every frame of it: its chunks, its colour chunks, its datastream and its rows, as
//! common/first_picture.rs reads it. A frame lies within the image, and the first is the picture.

#![no_main]

use std::task::Poll;

use apiclient_images::animation::Canvas;
use apiclient_images::png;
use libfuzzer_sys::fuzz_target;

#[path = "../common/first_picture.rs"]
mod first_picture;

fuzz_target!(|data: &[u8]| {
    let Some((file, image, first)) = first_picture::read(data) else {
        return;
    };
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
        assert!(shown == first, "the first picture, by the two ways to it");
    }
});
