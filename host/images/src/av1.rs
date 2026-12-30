//! A picture of AV1 as AVIF has one, which is the first frame that a stream shows: the decoder is that of films (video/src/av1), and its samples are given
//! in 16 bits, whatever their depth.

use std::ops::Range;
use std::sync::Arc;
use std::task::{Poll, ready};

use video::av1::{self, Work};
use video::{Budget, Frame as Made, Wrong};

pub use video::av1::Color;

pub struct Plane {
    pub samples: Vec<u16>,
    pub stride: usize,
    pub width: usize,
    pub height: usize,
}

impl Plane {
    pub fn row(&self, y: usize) -> &[u16] {
        &self.samples[y * self.stride..][..self.stride]
    }
}

/// A decoded frame.
pub struct Frame {
    /// Luma, and the two chroma planes where there are any.
    pub planes: Vec<Plane>,
    pub color: Color,
}

/// Why a stream has no picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// Its bytes end before the picture does.
    Cut,
    Broken(&'static str),
    /// It is of a kind that is not built.
    Unbuilt(&'static str),
}

/// What the headers of a stream state, and what is not built of a picture that is to be `size` wide and high. None are bytes that are damaged before that.
pub fn head(of: &[u8], size: [u32; 2]) -> Option<(Color, Option<&'static str>)> {
    let head = av1::head(of)?;
    let unbuilt = match head.size {
        _ if head.is_layered => Some("a picture in layers"),
        None => Some("a frame that is made of others"),
        Some(own) if own != size.map(|side| side as usize) => {
            Some("a picture that is coded in another size than its own")
        }
        Some(_) => None,
    };
    Some((head.color, unbuilt))
}

pub struct Decoder {
    /// The bytes, until its frame is begun.
    of: Option<(Arc<[u8]>, Range<usize>)>,
    decoder: av1::Decoder,
    /// The frame, and what is to be done for it.
    frame: Option<Arc<Made>>,
    works: std::vec::IntoIter<Work>,
    work: Option<Work>,
    planes: Vec<Plane>,
}

impl Decoder {
    /// Of the OBUs in a part of the bytes, for a frame that is `size` wide and high.
    pub fn new(bytes: Arc<[u8]>, part: Range<usize>, size: [usize; 2]) -> Decoder {
        // What a picture weighs is held against its size before anything is made for it.
        let budget = Budget::new(usize::MAX / 2);
        Decoder {
            of: Some((bytes, part)),
            decoder: av1::Decoder::of_size(budget, size),
            frame: None,
            works: Vec::new().into_iter(),
            work: None,
            planes: Vec::new(),
        }
    }

    /// Goes on by about `work` bytes read and made. The frame is given once.
    pub fn step(&mut self, work: &mut usize) -> Poll<Result<Frame, Fault>> {
        let fault = |wrong| match wrong {
            Wrong::Cut => Fault::Cut,
            _ => Fault::Broken("the bytes of AV1"),
        };
        if let Some((bytes, part)) = self.of.take() {
            *work = work.saturating_sub(part.len());
            let (frame, works) = match self.decoder.begins(&bytes[part]) {
                Ok(begun) => begun,
                Err(wrong) => return Poll::Ready(Err(fault(wrong))),
            };
            (self.frame, self.works) = (Some(frame), works.into_iter());
        }
        loop {
            if *work == 0 {
                return Poll::Pending;
            }
            if self.work.is_none() {
                self.work = self.works.next();
            }
            let Some(own) = &mut self.work else { break };
            if let Err(wrong) = ready!(own.goes_on(work)) {
                return Poll::Ready(Err(fault(wrong)));
            }
            self.work = None;
        }
        let of = self.frame.as_ref().expect("it is given once");
        let color = self.decoder.color().expect("a sequence before a frame");
        let count = if color.is_mono { 1 } else { 3 };
        while self.planes.len() < count {
            if *work == 0 {
                return Poll::Pending;
            }
            let plane = plane(of, self.planes.len(), color);
            *work = work.saturating_sub(plane.samples.len());
            self.planes.push(plane);
        }
        let planes = std::mem::take(&mut self.planes);
        self.frame = None;
        Poll::Ready(Ok(Frame { planes, color }))
    }
}

/// What is shown of a plane.
fn plane(of: &Made, plane: usize, color: Color) -> Plane {
    let [x, y] = if plane > 0 { color.subsampling } else { [0; 2] };
    let [_, right, _, bottom] = of.crop.map(|side| side as usize);
    let width = (of.width - right).div_ceil(1 << x);
    let height = (of.height - bottom).div_ceil(1 << y);
    let mut samples = Vec::with_capacity(width * height);
    for row in 0..height {
        match of.depth {
            8 => samples.extend(
                of.row::<u8>(plane, row)[..width]
                    .iter()
                    .map(|of| u16::from(*of)),
            ),
            _ => samples.extend_from_slice(&of.row::<u16>(plane, row)[..width]),
        }
    }
    Plane {
        samples,
        stride: width,
        width,
        height,
    }
}
