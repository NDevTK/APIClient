//! A picture's first decode over a file whose first two bytes say how much work each step is given, and are no part of it.
//!
//! Nothing panics, and every step does something. A file's header and its first picture answer the same size, and a decode by steps
//! answers what a whole one does. An image over PIXELS_MAX is not decoded: what a large one takes is room and time, and no other
//! path.

use std::sync::Arc;

use apiclient_images::{Decode, End, Goal, Image, Step};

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

/// The file, and the picture where it has one.
pub fn read(data: &[u8]) -> Option<(Arc<[u8]>, Image, Vec<u8>)> {
    let (work, file) = data.split_first_chunk::<2>()?;
    let work = 1 + usize::from(u16::from_le_bytes(*work));
    let file: Arc<[u8]> = file.into();
    let (header_end, header, _) = decode(&file, Goal::Header, work);
    let first = decode(&file, Goal::FirstFrame, work);
    assert_eq!(first.1, header);
    let Some(image) = header else {
        assert_eq!(first.0, header_end);
        return None;
    };
    if first.0.is_none() {
        return None;
    }
    let whole = decode(&file, Goal::FirstFrame, usize::MAX);
    assert!(
        first == whole,
        "by steps {:?}, whole {:?}",
        first.0,
        whole.0
    );
    Some((file, image, first.2))
}
