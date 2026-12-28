//! An encoded image's bytes to its natural size, its metadata and its first frame as non-premultiplied RGBA8, top row first: what
//! Blink's ImageDecoder answers in Chrome 159.0.8154.112, damaged and cut files included. A file's colour profile is read and its
//! samples are made sRGB here (color.rs), so a frame has no profile beside it.
//!
//! A decode has the whole file and goes by steps, each of the work its caller gives it. How much that takes is a function of the
//! file. The bitmap is the caller's: a decode states the size and draws into what it is given.
//!
//! An animated file is read frame by frame (`png::Reader`, `animation::Canvas`), and `Decode` gives its first picture alone.

pub mod animation;
pub mod av1;
mod avif;
mod bmp;
mod color;
pub mod crc32;
pub mod exif;
mod gif;
mod ico;
mod jpeg;
mod jxl;
pub mod png;
mod prefix;
mod webp;

use std::sync::Arc;
use std::task::Poll;

/// What a decode is asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Goal {
    /// The size and the metadata, as far as Chrome reads before it answers the size.
    Header,
    FirstFrame,
}

/// How a decode ended. An image that has a size keeps it, and a bitmap the pixels drawn, whichever way it ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    Done,
    /// The bytes ended before what was asked for did.
    Incomplete,
    /// The bytes are not the format's, and how.
    Corrupt(&'static str),
    /// The bytes are of a kind that is not built, which Chrome shows.
    Unbuilt(&'static str),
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
    /// The size the image is to be shown at, where the file states one that is not its own.
    pub density_corrected: Option<(u32, u32)>,
    /// Whether the colours of its picture are multiplied by their alpha already.
    pub is_multiplied: bool,
    /// How many frames the file states it holds, and how often they are played, 0 for without end.
    pub frames: u32,
    pub plays: u32,
}

/// What a step came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// Its work was done before the decode's was.
    Rest,
    /// The size is known, and the next step draws. A decode of the header alone ends instead.
    Sized,
    Ended(End),
}

/// A decode of a file's first picture.
pub struct Decode {
    goal: Goal,
    reader: Reader,
    at: At,
    image: Option<Image>,
}

enum Reader {
    Png(Box<png::Reader>),
    Jpeg(Box<jpeg::Reader>),
    Gif(Box<gif::Reader>),
    WebP(Box<webp::Reader>),
    Avif(Box<avif::Reader>),
    Bmp(Box<bmp::Reader>),
    Ico(Box<ico::Reader>),
    Jxl(Box<jxl::Reader>),
}

impl Reader {
    fn open(&mut self, work: &mut usize) -> Poll<Result<Image, End>> {
        match self {
            Reader::Png(r) => r.open(work),
            Reader::Jpeg(r) => r.open(work),
            Reader::Gif(r) => r.open(work),
            Reader::WebP(r) => r.open(work),
            Reader::Avif(r) => r.open(work),
            Reader::Bmp(r) => r.open(),
            Reader::Ico(r) => r.open(work),
            Reader::Jxl(r) => r.open(work),
        }
    }

    /// What makes the picture's samples sRGB, and how many of its `rows` were drawn.
    fn to_srgb(&self, rows: usize) -> (&[color::Conversion], usize) {
        match self {
            Reader::Png(r) => (r.to_srgb(), rows),
            Reader::Jpeg(r) => (r.to_srgb(), r.drawn()),
            // It names no colour space.
            Reader::Gif(_) => (&[], rows),
            Reader::WebP(r) => (r.to_srgb(), rows),
            // Its rows are sRGB's already.
            Reader::Avif(_) => (&[], rows),
            Reader::Bmp(r) => (r.to_srgb(), rows),
            Reader::Ico(r) => (r.to_srgb(), rows),
            Reader::Jxl(r) => (r.to_srgb(), rows),
        }
    }
}

enum At {
    Header,
    /// Before the first frame.
    Sized,
    /// The first frame, at its place.
    Draw(animation::Place),
    /// The picture's samples up to a byte are made sRGB by one of the reader's conversions and all before it.
    Color {
        made: usize,
        byte: usize,
        end: End,
    },
    Ended(End),
}

/// Pixels a conversion makes at once.
const CONVERTED: usize = 4096;

impl Decode {
    pub fn new(bytes: Arc<[u8]>, goal: Goal) -> Decode {
        let reader = if jpeg::is(&bytes) {
            Reader::Jpeg(Box::new(jpeg::Reader::new(bytes)))
        } else if gif::is(&bytes) {
            Reader::Gif(Box::new(gif::Reader::new(bytes)))
        } else if webp::is(&bytes) {
            Reader::WebP(Box::new(webp::Reader::new(bytes)))
        } else if avif::is(&bytes) {
            Reader::Avif(Box::new(avif::Reader::new(bytes)))
        } else if bmp::is(&bytes) {
            Reader::Bmp(Box::new(bmp::Reader::new(bytes, false)))
        } else if jxl::is(&bytes) {
            Reader::Jxl(Box::new(jxl::Reader::new(bytes)))
        } else if ico::is(&bytes) {
            Reader::Ico(Box::new(ico::Reader::new(bytes)))
        } else {
            Reader::Png(Box::new(png::Reader::new(bytes)))
        };
        Decode {
            goal,
            reader,
            at: At::Header,
            image: None,
        }
    }

    /// Goes on by about `work` bytes read and made, and leaves in it what it did not need. Once the size is known `rgba` is the
    /// picture's `width * height * 4` bytes, zero at first and the same at each step.
    pub fn step(&mut self, work: &mut usize, rgba: &mut [u8]) -> Step {
        loop {
            match &mut self.at {
                At::Ended(end) => return Step::Ended(*end),
                _ if *work == 0 => return Step::Rest,
                At::Header => match self.reader.open(work) {
                    Poll::Pending => return Step::Rest,
                    Poll::Ready(Err(end)) => self.at = At::Ended(end),
                    Poll::Ready(Ok(image)) => {
                        self.image = Some(image);
                        match self.goal {
                            Goal::Header => self.at = At::Ended(End::Done),
                            Goal::FirstFrame => {
                                self.at = At::Sized;
                                return Step::Sized;
                            }
                        }
                    }
                },
                At::Sized => {
                    let frame = match &mut self.reader {
                        Reader::Jpeg(_) | Reader::Bmp(_) | Reader::Ico(_) => {
                            self.at = At::Draw(animation::Place::default());
                            continue;
                        }
                        Reader::Png(r) => r.next_frame(work),
                        Reader::Gif(r) => r.next_frame(work),
                        Reader::WebP(r) => r.next_frame(),
                        Reader::Avif(r) => r.next_frame(),
                        Reader::Jxl(r) => r.next_frame(),
                    };
                    match frame {
                        Poll::Pending => return Step::Rest,
                        Poll::Ready(Err(end)) => self.at = At::Ended(end),
                        Poll::Ready(Ok(frame)) => self.at = At::Draw(frame.place),
                    }
                }
                At::Draw(place) => {
                    let image = self.image.expect("a frame of an image");
                    let stride = image.width as usize * 4;
                    assert_eq!(rgba.len(), stride * image.height as usize);
                    let first = place.y as usize * stride + place.x as usize * 4;
                    let all = rgba.len();
                    let drawn = match &mut self.reader {
                        Reader::Png(r) => r.draw(work, &mut rgba[first..], stride),
                        Reader::Jpeg(r) => r.draw(work, rgba),
                        Reader::Gif(r) => r.draw(work, &mut rgba[first.min(all)..], stride),
                        Reader::WebP(r) => r.draw(work, &mut rgba[first..], stride),
                        Reader::Avif(r) => r.draw(work, rgba, stride),
                        Reader::Bmp(r) => r.draw(work, rgba, stride),
                        Reader::Ico(r) => r.draw(work, rgba, stride),
                        Reader::Jxl(r) => r.draw(work, rgba, stride),
                    };
                    match drawn {
                        Poll::Pending => return Step::Rest,
                        Poll::Ready(end) => {
                            self.at = At::Color {
                                made: 0,
                                byte: 0,
                                end,
                            }
                        }
                    }
                }
                At::Color { made, byte, end } => {
                    let image = self.image.expect("a frame of an image");
                    let (conversions, rows) = self.reader.to_srgb(image.height as usize);
                    let drawn = rows * image.width as usize * 4;
                    match conversions.get(*made) {
                        None => self.at = At::Ended(*end),
                        Some(_) if *byte == drawn => (*made, *byte) = (*made + 1, 0),
                        Some(conversion) => {
                            let to = drawn.min(*byte + 4 * CONVERTED);
                            conversion.convert(&mut rgba[*byte..to]);
                            *work = work.saturating_sub(to - *byte);
                            *byte = to;
                        }
                    }
                }
            }
        }
    }

    /// What the file's header states, once it was read. An image without it has no size, which Chrome fires `error` for.
    pub fn image(&self) -> Option<Image> {
        self.image
    }
}

/// A whole decode by steps of `work`: how it ended, what the header states, the picture, and the number of steps.
#[cfg(test)]
fn decode(bytes: &[u8], goal: Goal, work: usize) -> (End, Option<Image>, Vec<u8>, usize) {
    let mut decode = Decode::new(bytes.into(), goal);
    let mut rgba = Vec::new();
    for steps in 1.. {
        match decode.step(&mut { work }, &mut rgba) {
            Step::Rest => (),
            Step::Sized => {
                let image = decode.image().expect("a size");
                rgba.resize(image.width as usize * image.height as usize * 4, 0);
            }
            Step::Ended(end) => return (end, decode.image(), rgba, steps),
        }
    }
    unreachable!()
}

/// Cases of a format: a file of each, and what Chrome made of it, which is the same whatever the work of a step is. A line is a
/// name, the file's bytes in hexadecimal, and `none` or the picture's size and the CRC-32 of its RGBA8, its colours multiplied by
/// their alpha, with the orientation it is turned by behind it where that is not the first.
#[cfg(test)]
fn as_chrome(cases: &str) {
    let byte = |digits: &[u8; 2]| {
        let digit = |of: u8| char::from(of).to_digit(16).expect("a digit") as u8;
        digit(digits[0]) << 4 | digit(digits[1])
    };
    let (mut wrong, mut count) = (Vec::new(), 0);
    for case in cases.lines().filter(|line| !line.starts_with('#')) {
        let fields: Vec<&str> = case.splitn(3, ' ').collect();
        let file: Vec<u8> = fields[1]
            .as_bytes()
            .as_chunks::<2>()
            .0
            .iter()
            .map(byte)
            .collect();
        for work in [usize::MAX, 1] {
            count += 1;
            let (end, image, mut rgba, _) = decode(&file, Goal::FirstFrame, work);
            let is_multiplied = image.is_some_and(|of| of.is_multiplied);
            for [color @ .., alpha] in rgba.as_chunks_mut::<4>().0 {
                // What is no colour multiplied by its alpha was one for the canvas that said them.
                color.iter_mut().for_each(|part| {
                    *part = match is_multiplied {
                        true => (*part).min(*alpha),
                        false => ((u32::from(*part) * u32::from(*alpha) + 127) / 255) as u8,
                    }
                });
            }
            let found = image.map_or("none".to_owned(), |of| {
                let turned = of
                    .exif
                    .orientation
                    .map_or(String::new(), |by| format!(" {by}"));
                format!(
                    "{}x{} {:08x}{turned}",
                    of.width,
                    of.height,
                    crc32::crc32(&rgba)
                )
            });
            if found != fields[2] {
                let name = fields[0];
                wrong.push(format!(
                    "{name} by {work}: {found}, not {}: {end:?}",
                    fields[2]
                ));
            }
        }
    }
    let all = wrong.join("\n");
    assert!(wrong.is_empty(), "{} of {count}\n{all}", wrong.len());
}

/// What the samples of a JPEG or WebP image stand for, which an embedded profile has to be one of (Blink's JPEGImageReader::Decode
/// and WEBPImageDecoder::ReadColorProfile).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Samples {
    Rgb,
    /// Its profile is a grey one, or one of red, green and blue.
    Grey,
    Cmyk,
}

/// What makes an image's samples sRGB's by the ICC profile that came with them.
pub struct Converter(Vec<color::Conversion>);

impl Converter {
    /// None where the profile is no profile for the samples, or changes none.
    pub fn new(icc: &[u8], samples: Samples) -> Option<Converter> {
        Some(Converter(color::of_icc(icc, samples))).filter(|c| !c.0.is_empty())
    }

    /// Converts pixels of four bytes in their place.
    pub fn convert(&self, pixels: &mut [u8]) {
        for conversion in &self.0 {
            conversion.convert(pixels);
        }
    }
}

/// Blink's ImageDecoder::SetSize: a bitmap's bytes are counted in an int32.
pub fn size_fits(width: u32, height: u32) -> bool {
    u64::from(width) * u64::from(height) * 4 <= i32::MAX as u64
}
