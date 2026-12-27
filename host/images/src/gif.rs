//! GIF89a (CompuServe, 31 July 1990) as Skia's SkWuffsCodec decodes it in Chrome 159: damaged and cut files keep what was drawn of them.
//!
//! What Chrome does and the standard does not say: the logical screen is made larger where the first image reaches out of it; a
//! colour that no table has is black; and an image that gives fewer pixels than its place has is cut there.

use std::sync::Arc;
use std::task::{Poll, ready};

use crate::animation::{Disposal, Frame, Place};
use crate::{End, Image};

mod lzw;

use lzw::Lzw;

/// The bytes, and the place in them.
struct Source {
    bytes: Arc<[u8]>,
    at: usize,
}

impl Source {
    fn take(&mut self, count: usize) -> Result<&[u8], End> {
        let from = self.at;
        let taken = self.bytes.get(from..from + count);
        self.at += count;
        taken.ok_or(End::Incomplete)
    }

    fn byte(&mut self) -> Result<u8, End> {
        self.take(1).map(|of| of[0])
    }

    fn pair(&mut self) -> Result<u32, End> {
        self.take(2)
            .map(|of| u32::from(u16::from_le_bytes([of[0], of[1]])))
    }

    /// The same of a picture, whose last may be cut, and whether it is.
    fn data(&mut self) -> Result<(&[u8], bool), End> {
        let size = usize::from(self.byte()?);
        let whole = self.at + size;
        let to = whole.min(self.bytes.len());
        let from = std::mem::replace(&mut self.at, whole);
        Ok((&self.bytes[from.min(to)..to], to < whole))
    }

    /// §15 "Data Sub-blocks": the next one, empty for the terminator.
    fn block(&mut self) -> Result<&[u8], End> {
        let size = self.byte()?;
        self.take(size.into())
    }

    /// The table of colours that these flags announce, if they do.
    fn colors(&mut self, flags: u8) -> Result<Option<Palette>, End> {
        if flags & 0x80 == 0 {
            return Ok(None);
        }
        let count = 2 << (flags & 7);
        let mut palette = BLACK;
        let given = self.take(3 * count)?.as_chunks::<3>().0;
        for (color, [r, g, b]) in palette.iter_mut().zip(given) {
            *color = [*r, *g, *b, 255];
        }
        Ok(Some(palette))
    }
}

type Palette = [[u8; 4]; 256];
const BLACK: Palette = [[0, 0, 0, 255]; 256];

/// §23 Graphic Control Extension, of the image behind it.
#[derive(Clone, Copy, Default)]
struct Control {
    disposal: Disposal,
    delay: u32,
    transparent: Option<u8>,
}

/// §20 Image Descriptor, with the table of colours.
struct Descriptor {
    place: Place,
    is_interlaced: bool,
    control: Control,
    palette: Box<Palette>,
}

struct Drawing {
    of: Descriptor,
    lzw: Lzw,
    /// How many pixels were drawn, in the file's order.
    drawn: usize,
}

pub struct Reader {
    from: Source,
    size: [u32; 2],
    colors: Option<Palette>,
    control: Control,
    plays: u32,
    /// The image that is next.
    next: Option<Descriptor>,
    drawing: Option<Drawing>,
    is_opened: bool,
    /// No further image is read behind one that was cut.
    ended: Option<End>,
}

pub fn is(bytes: &[u8]) -> bool {
    bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a")
}

impl Reader {
    pub fn new(bytes: Arc<[u8]>) -> Reader {
        Reader {
            from: Source { bytes, at: 6 },
            size: [0; 2],
            colors: None,
            control: Control::default(),
            plays: 1,
            next: None,
            drawing: None,
            is_opened: false,
            ended: None,
        }
    }

    /// Reads as far as the first image, which the size goes by too.
    pub fn open(&mut self, work: &mut usize) -> Poll<Result<Image, End>> {
        if !self.is_opened {
            if let Err(end) = self.screen() {
                return Poll::Ready(Err(end));
            }
            self.is_opened = true;
        }
        let first = match ready!(self.seek(work)) {
            Ok(Some(first)) => Some(first),
            // The picture is empty.
            Ok(None) => None,
            Err(end) => return Poll::Ready(Err(end)),
        };
        if let Some(Descriptor { place, .. }) = &first {
            let reach = [place.x + place.width, place.y + place.height];
            self.size = [0, 1].map(|axis| self.size[axis].max(reach[axis]));
        } else {
            self.ended = Some(End::Done);
        }
        self.next = first;
        let [width, height] = self.size;
        if width == 0 || height == 0 || !crate::size_fits(width, height) {
            return Poll::Ready(Err(End::Corrupt("a size Chrome does not decode")));
        }
        Poll::Ready(Ok(Image {
            width,
            height,
            // A file does not say how many it holds.
            frames: 1,
            plays: self.plays,
            ..Image::default()
        }))
    }

    /// §18 Logical Screen Descriptor, and §19 Global Color Table.
    fn screen(&mut self) -> Result<(), End> {
        let size = [self.from.pair()?, self.from.pair()?];
        let flags = self.from.byte()?;
        self.from.take(2)?;
        self.colors = self.from.colors(flags)?;
        self.size = size;
        Ok(())
    }

    /// Goes on to the next image. None where the file has no further one.
    fn seek(&mut self, work: &mut usize) -> Poll<Result<Option<Descriptor>, End>> {
        loop {
            if *work == 0 {
                return Poll::Pending;
            }
            let from = self.from.at;
            let found = self.block();
            *work = work.saturating_sub(self.from.at - from);
            match found {
                Ok(None) => {}
                Ok(Some(found)) => return Poll::Ready(Ok(found)),
                Err(end) => return Poll::Ready(Err(end)),
            }
        }
    }

    /// Reads a block: the image that it begins, or that it is the last.
    #[expect(clippy::option_option, reason = "a block may be none of the two")]
    fn block(&mut self) -> Result<Option<Option<Descriptor>>, End> {
        match self.from.byte()? {
            b',' => self.descriptor().map(|of| Some(Some(of))),
            b'!' => self.extension().map(|()| None),
            // The trailer, and Chrome has whatever else be one.
            _ => Ok(Some(None)),
        }
    }

    fn extension(&mut self) -> Result<(), End> {
        match self.from.byte()? {
            0xF9 => {
                let of = <[u8; 6]>::try_from(self.from.take(6)?).expect("so many were taken");
                let [4, flags, low, high, transparent, 0] = of else {
                    return Err(End::Corrupt("a graphic control of another size"));
                };
                self.control = Control {
                    disposal: match flags >> 2 & 7 {
                        2 => Disposal::Clear,
                        3 | 4 => Disposal::Restore,
                        _ => Disposal::Keep,
                    },
                    delay: u32::from(u16::from_le_bytes([low, high])) * 10,
                    transparent: (flags & 1 != 0).then_some(transparent),
                };
                return Ok(());
            }
            0xFF => {
                let name = self.from.block()?;
                let is_loop = name == b"NETSCAPE2.0" || name == b"ANIMEXTS1.0";
                if name.is_empty() {
                    return Ok(());
                }
                let first = self.from.block()?;
                if let [1, low, high] = *first
                    && is_loop
                {
                    let again = u32::from(u16::from_le_bytes([low, high]));
                    self.plays = if again == 0 { 0 } else { again + 1 };
                }
                if first.is_empty() {
                    return Ok(());
                }
            }
            _ => {}
        }
        while !self.from.block()?.is_empty() {}
        Ok(())
    }

    fn descriptor(&mut self) -> Result<Descriptor, End> {
        let from = &mut self.from;
        let place = Place {
            x: from.pair()?,
            y: from.pair()?,
            width: from.pair()?,
            height: from.pair()?,
        };
        let flags = from.byte()?;
        let own = from.colors(flags)?;
        let control = std::mem::take(&mut self.control);
        let mut palette = Box::new(own.or(self.colors).unwrap_or(BLACK));
        if let Some(transparent) = control.transparent {
            palette[usize::from(transparent)] = [0; 4];
        }
        Ok(Descriptor {
            place,
            is_interlaced: flags & 0x40 != 0,
            control,
            palette,
        })
    }

    /// The next image. Behind the last one it ends with `End::Done`.
    pub fn next_frame(&mut self, work: &mut usize) -> Poll<Result<Frame, End>> {
        debug_assert!(self.drawing.is_none(), "a frame that is not drawn");
        if let Some(end) = self.ended {
            return Poll::Ready(Err(end));
        }
        let of = match self.next.take() {
            Some(next) => next,
            None => match ready!(self.seek(work)) {
                Ok(Some(next)) => next,
                Ok(None) => return Poll::Ready(Err(End::Done)),
                Err(end) => return Poll::Ready(Err(end)),
            },
        };
        let lzw = match self.from.byte() {
            Ok(bits @ 0..=8) => Lzw::new(bits),
            Ok(_) => return Poll::Ready(Err(End::Corrupt("letters of more than eight bits"))),
            Err(end) => return Poll::Ready(Err(end)),
        };
        // A later image may reach out of the picture, which the first made its size.
        let [width, height] = self.size;
        let mut place = of.place;
        (place.x, place.y) = (place.x.min(width), place.y.min(height));
        place.width = place.width.min(width - place.x);
        place.height = place.height.min(height - place.y);
        let frame = Frame {
            place,
            duration_ms: of.control.delay,
            disposal: of.control.disposal,
            over: true,
        };
        self.drawing = Some(Drawing { of, lzw, drawn: 0 });
        Poll::Ready(Ok(frame))
    }

    /// Draws the image into `rgba`, whose first pixel is that of its place.
    pub fn draw(&mut self, work: &mut usize, rgba: &mut [u8], stride: usize) -> Poll<End> {
        let drawing = self.drawing.as_mut().expect("a frame to draw");
        let end = loop {
            if *work == 0 {
                return Poll::Pending;
            }
            let (block, is_cut) = match self.from.data() {
                Ok(data) => data,
                Err(end) => break end,
            };
            let is_whole = drawing.is_whole();
            if block.is_empty() && !is_cut {
                break if is_whole { End::Done } else { End::Incomplete };
            }
            *work = work.saturating_sub(block.len());
            if is_whole {
                continue;
            }
            let read = drawing.lzw.read(block);
            let made = std::mem::take(&mut drawing.lzw.made);
            *work = work.saturating_sub(made.len());
            drawing.put(&made, self.size, rgba, stride);
            // What comes behind the last pixel is of no picture.
            if let Err(why) = read
                && !drawing.is_whole()
            {
                break End::Corrupt(why);
            }
            if is_cut && !drawing.is_whole() {
                break End::Incomplete;
            }
        };
        if end != End::Done {
            self.ended = Some(end);
        }
        self.drawing = None;
        Poll::Ready(end)
    }
}

impl Drawing {
    fn count(&self) -> usize {
        self.of.place.width as usize * self.of.place.height as usize
    }

    fn is_whole(&self) -> bool {
        self.drawn == self.count()
    }

    /// The row of the image that comes at this place in the file, and how many rows it is drawn over until those come: the four passes of
    /// Appendix E "Interlaced Images".
    fn row(&self, at: usize) -> [usize; 2] {
        if !self.of.is_interlaced {
            return [at, 1];
        }
        let height = self.of.place.height as usize;
        let mut before = 0;
        for (first, step, over) in [(0, 8, 8), (4, 8, 4), (2, 4, 2), (1, 2, 1)] {
            let count = height.saturating_sub(first).div_ceil(step);
            if at < before + count {
                return [first + (at - before) * step, over];
            }
            before += count;
        }
        unreachable!("the passes have each row once")
    }

    /// Draws the next pixels, by their places in the palette, as far as the picture of this size goes.
    fn put(&mut self, made: &[u8], [width, height]: [u32; 2], rgba: &mut [u8], stride: usize) {
        let place = self.of.place;
        let (wide, high) = (place.width as usize, place.height as usize);
        let shown = [
            width.saturating_sub(place.x),
            height.saturating_sub(place.y),
        ];
        let shown = shown.map(|side| side as usize);
        let left = self.count() - self.drawn;
        let mut made = &made[..made.len().min(left)];
        while !made.is_empty() {
            let column = self.drawn % wide;
            let (now, rest) = made.split_at(made.len().min(wide - column));
            let [row, over] = self.row(self.drawn / wide);
            // What shows through would show those rows.
            let over = if self.of.control.transparent.is_some() {
                1
            } else {
                over
            };
            let bottom = (row + over).min(high).min(shown[1]);
            if row < bottom {
                let from = row * stride;
                let across = 4 * shown[0].min(wide);
                let to = rgba[from..][..across].as_chunks_mut::<4>().0;
                for (to, color) in to.iter_mut().skip(column).zip(now) {
                    *to = self.of.palette[usize::from(*color)];
                }
                // The rows below it have it as well once it is whole.
                if column + now.len() == wide {
                    for row in row + 1..bottom {
                        rgba.copy_within(from..from + across, row * stride);
                    }
                }
            }
            self.drawn += now.len();
            made = rest;
        }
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
        let cases = include_str!("gif/testdata/cases.txt").lines();
        let mut wrong = Vec::new();
        for case in cases.filter(|line| !line.starts_with('#')) {
            let fields: Vec<&str> = case.split(' ').collect();
            let (name, file) = (fields[0], bytes(fields[1]));
            for work in [usize::MAX, 1] {
                let (end, image, rgba, _) = decode(&file, Goal::FirstFrame, work);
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
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }
}
