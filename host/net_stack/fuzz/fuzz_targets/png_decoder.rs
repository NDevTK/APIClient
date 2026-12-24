//! The image process's PNG decoder over a file, every frame of it: its chunks, its colour chunks, its datastream and its rows. The
//! file's first two bytes say how much work each step is given, and are no part of it.
//!
//! Nothing panics, and every step does something. A file's header and its first picture answer the same size, a decode by steps
//! answers what a whole one does, and a frame lies within the image and has all its bytes. An image over ROOM is refused: what a
//! large one takes is room and time, and no other path.

#![no_main]

use std::sync::Arc;
use std::task::Poll;

use apiclient_images::animation::Canvas;
use apiclient_images::{Decode, End, Goal, Image, png};
use libfuzzer_sys::fuzz_target;

const ROOM: u64 = 4 << 20;

type Answer = (End, Option<Image>, Option<Vec<u8>>);

fn decode(file: &Arc<[u8]>, goal: Goal, work: usize) -> Answer {
    let mut decode = Decode::new(file.clone(), goal, ROOM);
    let end = loop {
        if let Some(end) = decode.step(work) {
            break end;
        }
    };
    (end, decode.image(), decode.take_rgba())
}

fuzz_target!(|data: &[u8]| {
    let Some((work, file)) = data.split_first_chunk::<2>() else {
        return;
    };
    let work = 1 + usize::from(u16::from_le_bytes(*work));
    let file: Arc<[u8]> = file.into();
    let (end, header, _) = decode(&file, Goal::Header, work);
    let (first_end, image, first) = decode(&file, Goal::FirstFrame, work);
    assert_eq!(image, header);
    let Some(image) = image else {
        assert_eq!(first_end, end);
        return;
    };
    let whole = decode(&file, Goal::FirstFrame, usize::MAX);
    assert_eq!(
        (first_end, Some(image), &first),
        (whole.0, whole.1, &whole.2)
    );
    let (width, height) = (image.width, image.height);
    if let Some(rgba) = &first {
        assert_eq!(rgba.len(), width as usize * height as usize * 4);
    }
    let Some(mut canvas) = Canvas::new(width, height, ROOM) else {
        assert!(first.is_none(), "a picture without room for one");
        return;
    };
    let mut reader = png::Reader::new(file, ROOM);
    let mut all = usize::MAX;
    assert!(matches!(reader.open(&mut all), Poll::Ready(Ok(i)) if i == image));
    let mut shown = None;
    while let Poll::Ready(Ok(frame)) = reader.next_frame(&mut all) {
        let p = frame.place;
        assert!(p.x + p.width <= width && p.y + p.height <= height, "{p:?}");
        if frame.rgba.is_empty() {
            break;
        }
        assert_eq!(frame.rgba.len(), p.width as usize * p.height as usize * 4);
        let mut picture = canvas.draw(&frame).to_vec();
        for conversion in reader.to_srgb() {
            conversion.convert(&mut picture);
        }
        shown.get_or_insert(picture);
    }
    assert_eq!(shown, first, "the first picture, by the two ways to it");
});
