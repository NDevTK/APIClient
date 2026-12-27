//! WebP (RFC 9649), as Blink's WEBPImageDecoder and libwebp have it in Chrome 159: a file whose chunks are damaged is no image, one that is
//! cut has a size and no picture, and a picture whose own bytes are damaged is there as far as they are good.
//!
//! Residual. Not covered: the frames of an animation behind the first, which are read (`next_frame`) and nothing plays. The next diff
//! builds: an animation's frames as moments of the page's clock. Absence shows as: a moving picture that stands still.

use std::sync::Arc;
use std::task::{Poll, ready};

use crate::animation::Frame;
use crate::{Converter, End, Image, Samples};

mod alpha;
mod bits;
mod bools;
mod container;
mod filter;
mod lossless;
mod lossy;
mod predict;
mod prefix;
mod rgb;
mod tables;
mod transform;

use alpha::Alpha;
use container::{Container, Picture};
use lossless::Lossless;
use lossy::Lossy;

pub use container::is;

const DAMAGED: End = End::Corrupt("the picture's own bytes");

enum Drawing {
    Lossless(Box<Lossless>),
    Lossy(Box<Lossy>, Option<Alpha>),
}

pub struct Reader {
    bytes: Arc<[u8]>,
    of: Option<Container>,
    to_srgb: Option<Converter>,
    next: usize,
    /// The picture that is drawn, with its size, whether its colours are to be opaque, and how many of its rows are written.
    drawing: Option<(Drawing, [usize; 2], usize)>,
}

impl Reader {
    pub fn new(bytes: Arc<[u8]>) -> Reader {
        Reader {
            bytes,
            of: None,
            to_srgb: None,
            next: 0,
            drawing: None,
        }
    }

    pub fn open(&mut self, work: &mut usize) -> Poll<Result<Image, End>> {
        // The chunks are named and stepped over, one after the other.
        *work = work.saturating_sub(self.bytes.len() / 64);
        let Some(of) = Container::read(&self.bytes) else {
            return Poll::Ready(Err(End::Corrupt("chunks that are none")));
        };
        let [width, height] = of.size;
        if !crate::size_fits(width, height) {
            return Poll::Ready(Err(End::Corrupt("a size Chrome does not decode")));
        }
        // The frames of an animation have no profile in Blink.
        let profile = of.profile.clone().filter(|_| !of.is_animated);
        let profile = profile.map(|at| Converter::new(&self.bytes[at], Samples::Rgb));
        self.to_srgb = profile.flatten();
        let image = Image {
            width,
            height,
            frames: of.pictures.len() as u32,
            plays: of.plays,
            is_multiplied: self.to_srgb.is_none(),
            ..Image::default()
        };
        self.of = Some(of);
        Poll::Ready(Ok(image))
    }

    pub fn to_srgb(&self) -> &[crate::color::Conversion] {
        self.to_srgb.as_ref().map_or(&[], |of| &of.0)
    }

    pub fn next_frame(&mut self) -> Poll<Result<Frame, End>> {
        debug_assert!(self.drawing.is_none(), "a frame that is not drawn");
        let of = self.of.as_ref().expect("an open reader");
        if of.is_cut {
            return Poll::Ready(Err(End::Incomplete));
        }
        let Some((frame, picture)) = of.pictures.get(self.next) else {
            return Poll::Ready(Err(End::Done));
        };
        self.next += 1;
        Poll::Ready(match self.begins(picture) {
            Some(drawing) => {
                let size = picture.size.map(|side| side as usize);
                let frame = *frame;
                self.drawing = Some((drawing, size, 0));
                Ok(frame)
            }
            None => Err(DAMAGED),
        })
    }

    fn begins(&self, of: &Picture) -> Option<Drawing> {
        let bytes = &self.bytes;
        if of.is_lossless {
            let of = Lossless::new(bytes.clone(), of.data.clone(), of.size, true);
            return Some(Drawing::Lossless(Box::new(of)));
        }
        let lossy = Lossy::new(bytes, of.data.clone(), of.size)?;
        let alpha = match &of.alpha {
            Some(at) => Some(Alpha::new(bytes, at.clone(), of.size)?),
            None => None,
        };
        Some(Drawing::Lossy(Box::new(lossy), alpha))
    }

    /// Draws the picture into `rgba`, whose first pixel is that of its place, a damaged one as far as Chrome does.
    pub fn draw(&mut self, work: &mut usize, rgba: &mut [u8], stride: usize) -> Poll<End> {
        let end = ready!(self.goes_on(work, rgba, stride));
        self.drawing = None;
        Poll::Ready(end)
    }

    fn goes_on(&mut self, work: &mut usize, rgba: &mut [u8], stride: usize) -> Poll<End> {
        let has_alpha = self.of.as_ref().is_some_and(|of| of.has_alpha);
        let is_multiplied = has_alpha && self.to_srgb.is_none();
        let (drawing, [across, down], row) = self.drawing.as_mut().expect("a frame to draw");
        let rows = match drawing {
            Drawing::Lossless(of) => ready!(of.step(work)).unwrap_or(0),
            Drawing::Lossy(of, alpha) => {
                ready!(of.step(work));
                let alpha = match alpha {
                    Some(alpha) => ready!(alpha.step(work, *down)),
                    None => *down,
                };
                of.shown(*down, alpha)
            }
        };
        while *row < rows {
            if *work == 0 {
                return Poll::Pending;
            }
            *work = work.saturating_sub(*across * 4);
            let to = &mut rgba[*row * stride..][..*across * 4];
            match drawing {
                Drawing::Lossless(of) => {
                    let pixels = &of.pixels[*row * *across..][..*across];
                    for (to, pixel) in to.as_chunks_mut::<4>().0.iter_mut().zip(pixels) {
                        *to = pixel.rotate_left(8).to_be_bytes();
                    }
                }
                Drawing::Lossy(of, alpha) => {
                    rgb::row(&of.planes, *row, *down, to);
                    let alpha = alpha.iter().flat_map(|of| &of.values[*row * *across..]);
                    for (to, alpha) in to.as_chunks_mut::<4>().0.iter_mut().zip(alpha) {
                        to[3] = *alpha;
                    }
                }
            }
            if is_multiplied {
                to.as_chunks_mut::<4>().0.iter_mut().for_each(multiply);
            }
            *row += 1;
        }
        Poll::Ready(if rows == *down { End::Done } else { DAMAGED })
    }
}

/// WebPApplyAlphaMultiply, which rounds down.
fn multiply(pixel: &mut [u8; 4]) {
    let [color @ .., alpha] = pixel;
    let by = u32::from(*alpha) * 32897;
    for part in color {
        *part = ((u32::from(*part) * by) >> 23) as u8;
    }
}

#[cfg(test)]
mod tests {
    use crate::crc32::crc32;
    use crate::{Goal, decode};

    fn bytes(hex: &str) -> Vec<u8> {
        let digits = hex.as_bytes().as_chunks::<2>().0;
        let digit = |of: u8| char::from(of).to_digit(16).expect("a digit") as u8;
        let byte = |[high, low]: &[u8; 2]| digit(*high) << 4 | digit(*low);
        digits.iter().map(byte).collect()
    }

    /// Every case is answered as Chrome answered it, whatever the work of a step is.
    #[test]
    fn as_chrome() {
        let cases = include_str!("webp/testdata/cases.txt").lines();
        let (mut wrong, mut count) = (Vec::new(), 0);
        for case in cases.filter(|line| !line.starts_with('#')) {
            let fields: Vec<&str> = case.split(' ').collect();
            let (name, file) = (fields[0], bytes(fields[1]));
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
                    format!("{}x{} {:08x}", of.width, of.height, crc32(&rgba))
                });
                let expected = fields[2..].join(" ");
                if found != expected {
                    wrong.push(format!(
                        "{name} by {work}: {found}, not {expected}: {end:?}"
                    ));
                }
            }
        }
        assert!(
            wrong.is_empty(),
            "{} of {count}\n{}",
            wrong.len(),
            wrong.join("\n")
        );
    }
}
