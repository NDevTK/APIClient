//! JPEG XL (ISO/IEC 18181), as Chrome 159 reads it: all that stands before the frames of a file is read first, so that one damaged in any of
//! them is no image, and then its frames in their order, some of which only others refer to.
//!
//! Residual. Not covered: a picture of a high dynamic range, which Chrome maps to the screen; and of one that is cut or damaged, a first section
//! that is not whole, the groups beside a broken one, and Chrome's smoothing of halves that are missing. The next diff builds: that mapping, for
//! AVIF too, and a first section read as far as it goes. Absence shows as: `error` for such a picture, nothing of a small progressive one that is
//! cut, and squares in a larger one.

mod bits;
mod blend;
mod blocks;
mod boxes;
mod dct;
mod entropy;
mod frame;
mod header;
mod icc;
mod kernels;
mod light;
mod modular;
mod noise;
mod patches;
mod plane;
mod splines;
mod transforms;
mod weighted;
mod weights;

pub use boxes::is;

use crate::animation;
use crate::exif::Exif;
use crate::{End, Samples, color};
use bits::Bits;
use frame::{Before, Decoder, Section};
use header::{Extra, Kind};
use std::sync::Arc;
use std::task::{Poll, ready};

/// Why there is no more of a picture.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Fault {
    /// The file ends before it does.
    Cut,
    Broken(&'static str),
    Unbuilt(&'static str),
}

impl From<Fault> for End {
    fn from(fault: Fault) -> End {
        match fault {
            Fault::Cut => End::Incomplete,
            Fault::Broken(how) => End::Corrupt(how),
            Fault::Unbuilt(what) => End::Unbuilt(what),
        }
    }
}

/// Samples that are made of an image or a frame, its rows taken for sixteen wide at least. Chrome makes four times as many, which are as many
/// bytes again as a process should give for one picture.
const MOST_SAMPLES: usize = 1 << 28;

/// The same of a file that a decoder of so many would not begin with (Blink's `kMaxDecodedSamples`).
const MOST_OF_CHROME: usize = 1 << 30;

fn check_size([width, height]: [usize; 2], extra: usize) -> Result<(), Fault> {
    match width
        .max(16)
        .saturating_mul(height)
        .saturating_mul(3 + extra)
    {
        0..MOST_SAMPLES => Ok(()),
        MOST_SAMPLES..MOST_OF_CHROME => Err(Fault::Unbuilt("a picture of more than 2^28 samples")),
        _ => Err(Fault::Broken("a picture larger than Chrome draws")),
    }
}

/// A frame as its header has it, and where its sections are. Those behind the end of the file are cut.
struct Coded {
    header: Arc<header::Frame>,
    sections: Vec<Section>,
}

pub struct Reader {
    bytes: Arc<[u8]>,
    image: Option<Arc<header::Image>>,
    stated: Option<crate::Image>,
    to_srgb: Vec<color::Conversion>,
    is_multiplied: bool,
    frames: std::vec::IntoIter<Coded>,
    /// There is less of the file than its last frame needs.
    is_cut: bool,
    before: Before,
    decoder: Option<Decoder>,
}

impl Reader {
    pub fn new(bytes: Arc<[u8]>) -> Reader {
        Reader {
            bytes,
            image: None,
            stated: None,
            to_srgb: Vec::new(),
            is_multiplied: false,
            frames: Vec::new().into_iter(),
            is_cut: false,
            before: Before::default(),
            decoder: None,
        }
    }

    pub fn open(&mut self, work: &mut usize) -> Poll<Result<crate::Image, End>> {
        if self.stated.is_none() {
            *work = work.saturating_sub(self.bytes.len() / 16 + 64);
            self.stated = Some(self.read()?);
        }
        ready!(self.read_hidden(work))?;
        Poll::Ready(Ok(self.stated.expect("just read")))
    }

    /// Reads the frames before the first that is shown, since one that is broken makes the file no image in Chrome.
    fn read_hidden(&mut self, work: &mut usize) -> Poll<Result<(), End>> {
        let image = self.image.clone().expect("an open reader");
        loop {
            if self.decoder.is_none() {
                if self
                    .frames
                    .as_slice()
                    .first()
                    .is_none_or(|of| of.header.is_shown())
                {
                    return Poll::Ready(Ok(()));
                }
                let next = self.frames.next().expect("just seen");
                self.decoder = Some(Decoder::new(
                    image.clone(),
                    next.header,
                    self.bytes.clone(),
                    next.sections,
                ));
            }
            let decoder = self.decoder.as_mut().expect("just made");
            let made = ready!(decoder.step(work, &mut self.before));
            self.decoder = None;
            match made {
                Err(Fault::Cut) if self.is_cut && self.frames.len() == 0 => {
                    self.before.forget_low()
                }
                Err(fault) => return Poll::Ready(Err(broken(fault))),
                Ok(_) => {}
            }
        }
    }

    /// Reads what stands before the frames, and the header of each.
    fn read(&mut self) -> Result<crate::Image, Fault> {
        let (stream, end) = boxes::codestream(&self.bytes);
        let stream: Arc<[u8]> = stream.into();
        // Whoever needs more than there is.
        let missing = |fault| if fault == Fault::Cut { end } else { fault };
        let mut bits = Bits::new(&stream);
        if bits.read(16).map_err(missing)? != 0x0aff {
            return Err(Fault::Broken("no codestream"));
        }
        let image = header::Image::next(&mut bits).map_err(missing)?;
        let extra = image.extra.len();
        for size in [Some([image.width, image.height]), image.preview]
            .into_iter()
            .flatten()
        {
            check_size(size, extra)?;
        }
        let icc = match image.encoding.has_profile {
            true => icc::read(&mut bits).map_err(missing)?,
            false => light::profile(&image.encoding)?,
        };
        bits.ends_byte().map_err(missing)?;
        let is_ink = image.extra.iter().any(|of| of.kind == Kind::Black);
        let samples = match image.encoding.is_grey {
            _ if is_ink => Samples::Cmyk,
            true => Samples::Grey,
            false => Samples::Rgb,
        };
        if is_ink && (image.is_xyb || !color::is_of(&icc, samples)) {
            return Err(Fault::Broken("inks without a profile"));
        }
        // An image whose colours are made ours has none of its own.
        if !image.is_xyb || image.encoding.is_made() {
            self.to_srgb = color::of_icc(&icc, samples);
        }
        // Chrome multiplies the colours of an sRGB picture before they are made bytes, and those of any other once they are sRGB's.
        let is_srgb = self.to_srgb.is_empty() && !image.encoding.is_grey && !is_ink;
        self.is_multiplied = is_srgb && image.extra.iter().any(is_alpha);
        let (frames, fault) = Reader::scan(&stream, &mut bits, &image);
        let is_animation = image.animation.is_some();
        match fault.map(missing) {
            None => {}
            Some(Fault::Cut) if !is_animation => self.is_cut = true,
            Some(fault) => return Err(fault),
        }
        let shown = frames.iter().filter(|of| of.header.is_shown()).count();
        let turned = image.turned > 4;
        let [width, height] = match turned {
            true => [image.height, image.width],
            false => [image.width, image.height],
        };
        let stated = crate::Image {
            width: width as u32,
            height: height as u32,
            exif: Exif::default(),
            density_corrected: None,
            is_multiplied: self.is_multiplied,
            frames: if is_animation { shown as u32 } else { 1 },
            plays: image.animation.map_or(1, |of| of.plays),
        };
        self.frames = frames.into_iter();
        self.bytes = stream;
        self.image = Some(Arc::new(image));
        Ok(stated)
    }

    /// The frames, and what ended them before the last.
    fn scan<'a>(
        stream: &'a [u8],
        bits: &mut Bits<'a>,
        image: &header::Image,
    ) -> (Vec<Coded>, Option<Fault>) {
        let mut all = Vec::new();
        let mut preview = image.preview;
        loop {
            let size = preview.unwrap_or([image.width, image.height]);
            let next = (|| {
                bits.ends_byte()?;
                let header = header::Frame::next(bits, image, size)?;
                check_size(header.full(), image.extra.len())?;
                if header.is_too_quick(image) {
                    return Err(Fault::Broken("more frames in a second than Chrome shows"));
                }
                Ok((header.sections(bits)?, header))
            })();
            let (sections, header) = match next {
                Ok(next) => next,
                Err(fault) => return (all, Some(fault)),
            };
            let start = bits.place();
            let len = sections.iter().map(|(at, len)| at + len).max().unwrap_or(0);
            let is_last = header.is_last;
            let within = |at: usize| (start + at).min(stream.len());
            let is_cut = start + len > stream.len();
            let coded = Coded {
                header: Arc::new(header),
                sections: sections
                    .into_iter()
                    .map(|(at, len)| Section {
                        at: within(at)..within(at + len),
                        is_whole: start + at + len <= stream.len(),
                    })
                    .collect(),
            };
            if preview.is_none() {
                all.push(coded);
            }
            if is_cut {
                return (all, Some(Fault::Cut));
            }
            *bits = Bits::at(stream, start + len);
            if is_last && preview.take().is_none() {
                return (all, None);
            }
        }
    }

    pub fn to_srgb(&self) -> &[color::Conversion] {
        &self.to_srgb
    }

    /// The next frame that is shown, before which there may be some that are not.
    pub fn next_frame(&mut self) -> Poll<Result<animation::Frame, End>> {
        let image = self.image.as_ref().expect("an open reader");
        let shown = self
            .frames
            .as_slice()
            .iter()
            .find(|of| of.header.is_shown());
        let ticks = match shown {
            Some(shown) => shown.header.ticks,
            // Of a picture that is cut there may be what is before it.
            None if self.is_cut => 0,
            None => return Poll::Ready(Err(End::Done)),
        };
        let ms = image.animation.map_or(0.0, |of| {
            f64::from(ticks) * 1000.0 * f64::from(of.seconds) / f64::from(of.ticks)
        });
        let [mut width, mut height] = [image.width as u32, image.height as u32];
        if image.turned > 4 {
            (width, height) = (height, width);
        }
        Poll::Ready(Ok(animation::Frame {
            place: animation::Place {
                x: 0,
                y: 0,
                width,
                height,
            },
            duration_ms: ms as u32,
            disposal: Default::default(),
            over: false,
        }))
    }

    /// Draws what frames that are not shown say of a picture that is cut before its own.
    fn draw_faint(&mut self, rgba: &mut [u8], stride: usize) -> End {
        let image = self.image.clone().expect("an open reader");
        self.is_cut = false;
        match self.before.faint(&image) {
            Ok(Some(mut planes)) => frame::draw(
                &mut planes,
                (&image, self.before.place),
                self.is_multiplied,
                rgba,
                stride,
            ),
            Ok(None) => {}
            Err(fault) => return fault.into(),
        }
        End::Incomplete
    }

    /// Draws the frame into `rgba`.
    pub fn draw(&mut self, work: &mut usize, rgba: &mut [u8], stride: usize) -> Poll<End> {
        let image = self.image.clone().expect("an open reader");
        loop {
            if self.decoder.is_none() {
                let Some(next) = self.frames.next() else {
                    return Poll::Ready(self.draw_faint(rgba, stride));
                };
                self.decoder = Some(Decoder::new(
                    image.clone(),
                    next.header,
                    self.bytes.clone(),
                    next.sections,
                ));
            }
            let decoder = self.decoder.as_mut().expect("just made");
            let made = ready!(decoder.step(work, &mut self.before));
            self.decoder = None;
            let is_last = self.is_cut && self.frames.len() == 0;
            match made {
                Ok(None) => {}
                Ok(Some(mut planes)) => {
                    frame::draw(
                        &mut planes,
                        (&image, self.before.place),
                        self.is_multiplied,
                        rgba,
                        stride,
                    );
                    self.is_cut &= !is_last;
                    return Poll::Ready(if is_last { End::Incomplete } else { End::Done });
                }
                Err(Fault::Cut) if is_last => {
                    self.is_cut = false;
                    return Poll::Ready(End::Incomplete);
                }
                Err(fault) => return Poll::Ready(broken(fault)),
            }
        }
    }
}

/// Of a frame that is all there, where what a section lacks is wrong.
fn broken(fault: Fault) -> End {
    match fault {
        Fault::Cut => End::Corrupt("a section that ends before its content"),
        fault => fault.into(),
    }
}

fn is_alpha(of: &Extra) -> bool {
    matches!(of.kind, Kind::Alpha { .. })
}

#[cfg(test)]
mod tests {
    #[test]
    fn as_chrome() {
        crate::as_chrome(include_str!("jxl/testdata/cases.txt"));
    }
}
