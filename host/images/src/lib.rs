//! An encoded image's bytes to its natural size, its metadata and its first frame as non-premultiplied RGBA8, top row first: what
//! Blink's ImageDecoder answers in Chrome 159.0.8154.112, damaged and cut files included. A file's colour profile is read and its
//! samples are made sRGB here (color.rs), so a frame has no profile beside it.
//!
//! A decode has the whole file and goes by steps, each of the work its caller gives it. How much that takes is a function of the file.
//!
//! An animated file is read frame by frame (`png::Reader`, `animation::Canvas`), and `Decode` gives its first picture alone. The C
//! engine asks for that one and nothing plays there.

pub mod animation;
mod color;
pub mod crc32;
pub mod exif;
pub mod png;

use std::sync::Arc;
use std::task::Poll;

/// What a decode is asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Goal {
    /// The size and the metadata, as far as Chrome reads before it answers the size.
    Header,
    FirstFrame,
}

/// How a decode ended. An image that has a size keeps it, and a frame the pixels decoded, whichever way it ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    Done,
    /// The bytes ended before what was asked for did.
    Incomplete,
    /// The bytes are not the format's, and how.
    Corrupt(&'static str),
    /// A bitmap of the image's size cannot be had.
    NoRoom,
}

/// The colour a file states its samples are in, as its chunks hold it.
#[derive(Clone, Debug, Default, PartialEq)]
struct Color {
    /// ITU-T H.273's primaries, transfer function, matrix and full-range flag.
    cicp: Option<[u8; 4]>,
    /// An ICC profile's bytes.
    icc: Option<Vec<u8>>,
    /// Stated to be sRGB, which outranks `gamma`.
    srgb: bool,
    /// The encoding's gamma, times 100000.
    gamma: Option<u32>,
    /// The white, red, green and blue points' x and y, times 100000.
    chromaticities: Option<[u32; 8]>,
}

/// What a file's header states.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub exif: exif::Exif,
    /// How many frames the file states it holds, and how often they are played, 0 for without end.
    pub frames: u32,
    pub plays: u32,
}

/// A decode of a file's first picture, a step at a time: for a caller that has other things to do.
pub struct Decode {
    goal: Goal,
    reader: png::Reader,
    room: u64,
    at: At,
    image: Option<Image>,
    rgba: Option<Vec<u8>>,
}

enum At {
    Header,
    Frame,
    /// The frame is a part of the picture, which has its rows up to one.
    Place(animation::Frame, u32),
    /// The picture's samples up to a byte are made sRGB by one of the reader's conversions and all before it.
    Color {
        made: usize,
        byte: usize,
        end: End,
    },
    Ended(End),
}

impl At {
    fn color(end: End) -> At {
        At::Color {
            made: 0,
            byte: 0,
            end,
        }
    }
}

/// Pixels a conversion makes at once.
const CONVERTED: usize = 4096;

impl Decode {
    /// Of `bytes`, with no more than `room` bytes for each of the bitmaps it takes: the frame, and the picture where the frame is a
    /// part of it.
    pub fn new(bytes: Arc<[u8]>, goal: Goal, room: u64) -> Decode {
        Decode {
            goal,
            reader: png::Reader::new(bytes, room),
            room,
            at: At::Header,
            image: None,
            rgba: None,
        }
    }

    /// Goes on by about `work` bytes read and made; how the decode ended, once it has.
    pub fn step(&mut self, mut work: usize) -> Option<End> {
        loop {
            match &mut self.at {
                At::Ended(end) => return Some(*end),
                _ if work == 0 => return None,
                At::Header => match self.reader.open(&mut work) {
                    Poll::Pending => return None,
                    Poll::Ready(Err(end)) => self.at = At::Ended(end),
                    Poll::Ready(Ok(image)) => {
                        self.image = Some(image);
                        self.at = match self.goal {
                            Goal::Header => At::Ended(End::Done),
                            Goal::FirstFrame => At::Frame,
                        };
                    }
                },
                At::Frame => match self.reader.next_frame(&mut work) {
                    Poll::Pending => return None,
                    Poll::Ready(Err(end)) => self.at = At::Ended(end),
                    Poll::Ready(Ok(frame)) => self.at = self.framed(frame),
                },
                At::Place(frame, y) => {
                    let image = self.image.expect("a frame of an image");
                    let rgba = self.rgba.as_mut().expect("a picture's room");
                    if *y == image.height {
                        self.at = At::color(frame.end);
                        continue;
                    }
                    let row = image.width as usize * 4;
                    let (place, start) = (frame.place, rgba.len());
                    rgba.resize(start + row, 0);
                    if (place.y..place.y + place.height).contains(y) {
                        let len = place.width as usize * 4;
                        let from = (*y - place.y) as usize * len;
                        rgba[start + place.x as usize * 4..][..len]
                            .copy_from_slice(&frame.rgba[from..from + len]);
                    }
                    *y += 1;
                    work = work.saturating_sub(row);
                }
                At::Color { made, byte, end } => {
                    let rgba = self.rgba.as_mut().expect("a picture");
                    match self.reader.to_srgb().get(*made) {
                        None => self.at = At::Ended(*end),
                        Some(_) if *byte == rgba.len() => (*made, *byte) = (*made + 1, 0),
                        Some(conversion) => {
                            let to = rgba.len().min(*byte + 4 * CONVERTED);
                            conversion.convert(&mut rgba[*byte..to]);
                            work = work.saturating_sub(to - *byte);
                            *byte = to;
                        }
                    }
                }
            }
        }
    }

    /// What there is to do with the first frame.
    fn framed(&mut self, frame: animation::Frame) -> At {
        let image = self.image.expect("a frame of an image");
        if frame.rgba.is_empty() {
            return At::Ended(frame.end);
        }
        if (frame.place.width, frame.place.height) == (image.width, image.height) {
            self.rgba = Some(frame.rgba);
            return At::color(frame.end);
        }
        self.rgba = bitmap(image.width, image.height, self.room);
        match self.rgba {
            Some(_) => At::Place(frame, 0),
            None => At::Ended(End::NoRoom),
        }
    }

    /// What the file's header states, once it was read. An image without it has no size, which Chrome fires `error` for.
    pub fn image(&self) -> Option<Image> {
        self.image
    }

    /// `width * height * 4` bytes of sRGB: what the first frame held of the picture, and transparent black elsewhere. None before the
    /// decode has ended, where it made no picture, and once taken.
    pub fn take_rgba(&mut self) -> Option<Vec<u8>> {
        match self.at {
            At::Ended(_) => self.rgba.take(),
            _ => None,
        }
    }
}

/// The whole decode of `bytes`: how it ended, what the header states, and the picture.
pub fn decode(bytes: &[u8], goal: Goal) -> (End, Option<Image>, Option<Vec<u8>>) {
    let mut decode = Decode::new(bytes.into(), goal, u64::MAX);
    let end = loop {
        if let Some(end) = decode.step(usize::MAX) {
            break end;
        }
    };
    (end, decode.image(), decode.take_rgba())
}

/// Makes the samples of an image, a grey one or not, sRGB's by the ICC profile that came with them.
pub fn convert_by_profile(icc: Vec<u8>, grey: bool, rgba: &mut [u8]) {
    let color = Color {
        icc: Some(icc),
        ..Color::default()
    };
    for c in color::to_srgb(&color, grey) {
        c.convert(rgba);
    }
}

/// Blink's ImageDecoder::SetSize: a bitmap's bytes are counted in an int32.
pub fn size_fits(width: u32, height: u32) -> bool {
    u64::from(width) * u64::from(height) * 4 <= i32::MAX as u64
}

/// An empty vector with the room of a bitmap; None where that is more than `room` bytes, or they are not had.
fn bitmap(width: u32, height: u32, room: u64) -> Option<Vec<u8>> {
    let len = u64::from(width) * u64::from(height) * 4;
    let len = usize::try_from(len).ok().filter(|_| len <= room)?;
    let mut rgba = Vec::new();
    rgba.try_reserve_exact(len).ok()?;
    Some(rgba)
}
