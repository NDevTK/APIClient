//! PNG (Portable Network Graphics (PNG) Specification, Third Edition) as Chrome decodes it: Skia's SkPngRustCodec over the png
//! crate. Whole files decode as the specification says. What is left of a damaged or cut one follows those two: which chunk ends the
//! decode and which is passed over (chunks.rs), and which rows of a broken datastream are drawn (datastream.rs).
//!
//! Named residual. Not covered: a 16-bit image whose profile is only near a colour space (color.rs), which Skia converts from its
//! 16-bit samples where the rows here are cut to 8 bits first. Next diff builds: 16-bit rows into the conversion. Absence shows as:
//! samples one level off Chrome's in a 16-bit image with a table profile.

mod adam7;
mod chunks;
mod datastream;
mod rows;

use std::sync::Arc;
use std::task::{Poll, ready};

use crate::animation::{Disposal, Frame, Place};
use crate::color::{self, Conversion};
use crate::{End, Image};
use adam7::{Pass, Passes};
use chunks::{Chunks, Control, Ihdr, Stop};
use datastream::Datastream;
use rows::Expander;

/// Skia's kMaxPNGSize, on each side.
const MAX_SIDE: u32 = 1_000_000;

/// A frame's rows on their way.
struct Drawing {
    place: Place,
    /// None for an indexed image without a palette.
    expander: Option<Expander>,
    data: Datastream,
    /// An interlaced frame's lines that are left, with the one being read; else how many rows are drawn.
    passes: Option<(Passes, Option<(Pass, u32)>)>,
    row: u32,
    /// Whether the rows are all drawn, and the image data is read to its end alone.
    drawn: bool,
}

/// A file's frames, in order. Each call takes the work it may do, counted in bytes read and made, and answers Pending where that
/// did not do.
pub struct Reader {
    chunks: Chunks,
    ihdr: Option<Ihdr>,
    to_srgb: Vec<Conversion>,
    /// How many frames there are to give: one, or as many as the animation states.
    left: u32,
    /// The next frame is the first. Whether the default image is passed over, which is no part of the animation.
    first: bool,
    passing: bool,
    /// Whether the reader stands before a frame's data that was found and not read.
    found: bool,
    drawing: Option<Drawing>,
}

/// `answer` with a rest made Pending, and what ends a decode an End.
fn poll<T>(answer: Result<T, Stop>) -> Poll<Result<T, End>> {
    Poll::Ready(match answer {
        Ok(v) => Ok(v),
        Err(Stop::Rest) => return Poll::Pending,
        Err(Stop::Cut) => Err(End::Incomplete),
        Err(Stop::Broken(why)) => Err(End::Corrupt(why)),
    })
}

impl Reader {
    pub fn new(bytes: Arc<[u8]>) -> Reader {
        Reader {
            chunks: Chunks::new(bytes),
            ihdr: None,
            to_srgb: Vec::new(),
            left: 0,
            first: true,
            passing: false,
            found: false,
            drawing: None,
        }
    }

    /// Reads up to the first image data, as Chrome does before it answers the size. An error is of an image without one.
    pub fn open(&mut self, work: &mut usize) -> Poll<Result<Image, End>> {
        self.chunks.work = *work;
        let answer = poll(self.chunks.find_image_data());
        *work = self.chunks.work;
        if let Err(end) = ready!(answer) {
            return Poll::Ready(Err(end));
        }
        let ihdr = *self.chunks.ihdr();
        if ihdr.width.max(ihdr.height) > MAX_SIDE || !crate::size_fits(ihdr.width, ihdr.height) {
            return Poll::Ready(Err(End::Corrupt("a size Chrome does not decode")));
        }
        // What is stated after the first image data is no part of the image's colour (chunks.rs).
        let color = std::mem::take(&mut self.chunks.color);
        self.to_srgb = color::to_srgb(&color, ihdr.kind.is_grey());
        self.ihdr = Some(ihdr);
        self.left = self.chunks.animation.unwrap_or(1);
        self.found = true;
        // The default image is a frame of an animation only where an fcTL goes before it.
        self.passing = self.chunks.animation.is_some() && self.chunks.frame.is_none();
        Poll::Ready(Ok(Image {
            width: ihdr.width,
            height: ihdr.height,
            exif: self.chunks.exif.unwrap_or_default(),
            // Skia's PNG codec takes the orientation alone.
            density_corrected: None,
            frames: self.left,
            plays: self.chunks.plays,
            is_multiplied: false,
        }))
    }

    /// What makes a picture of the frames sRGB's, once the reader is open.
    pub fn to_srgb(&self) -> &[Conversion] {
        &self.to_srgb
    }

    /// The next frame, once the reader is open and has drawn the one before; Done after the last, and else why the file has no more of
    /// them.
    pub fn next_frame(&mut self, work: &mut usize) -> Poll<Result<Frame, End>> {
        debug_assert!(self.drawing.is_none(), "a frame that is not drawn");
        if self.left == 0 {
            return Poll::Ready(Err(End::Done));
        }
        self.chunks.work = *work;
        let answer = poll(self.find_frame());
        *work = self.chunks.work;
        if matches!(answer, Poll::Ready(Err(_))) {
            self.left = 0;
        }
        answer
    }

    /// Draws the frame `next_frame` gave into `rgba`, transparent black at first, whose rows are `stride` bytes apart, not
    /// premultiplied and in the file's colours. Answers how it ended. A frame that did not end Done is an animation's last.
    pub fn draw(&mut self, work: &mut usize, rgba: &mut [u8], stride: usize) -> Poll<End> {
        self.chunks.work = *work;
        let drawing = self.drawing.as_mut().expect("a frame to draw");
        let answer = poll(drawing.draw(&mut self.chunks, rgba, stride));
        *work = self.chunks.work;
        let end = ready!(answer).err().unwrap_or(End::Done);
        self.left = if end == End::Done { self.left - 1 } else { 0 };
        self.first = false;
        self.drawing = None;
        Poll::Ready(end)
    }

    /// Reads up to the next frame's data.
    fn find_frame(&mut self) -> Result<Frame, Stop> {
        if self.passing {
            self.chunks.pass_image_data()?;
            (self.passing, self.found) = (false, false);
        }
        if !self.found {
            self.chunks.find_image_data()?;
        }
        self.found = false;
        let ihdr = self.ihdr.expect("an open reader");
        let control = self.chunks.frame.unwrap_or(Control {
            place: Place {
                x: 0,
                y: 0,
                width: ihdr.width,
                height: ihdr.height,
            },
            duration_ms: 0,
            disposal: Disposal::Keep,
            over: false,
        });
        let place = control.place;
        let palette = self.chunks.palette.as_deref();
        let transparency = self.chunks.transparency.as_deref();
        self.drawing = Some(Drawing {
            place,
            expander: Expander::new(&ihdr, palette, transparency),
            data: Datastream::new(ihdr.data_len(&place)),
            passes: ihdr.interlaced.then(|| {
                let mut passes = Passes::new(place.width, place.height);
                let first = passes.next();
                (passes, first)
            }),
            row: 0,
            drawn: false,
        });
        Ok(Frame {
            place,
            duration_ms: control.duration_ms,
            // PNG §11.3.6.2: before the first frame there is nothing to restore.
            disposal: match control.disposal {
                Disposal::Restore if self.first => Disposal::Clear,
                d => d,
            },
            over: control.over && !self.first,
        })
    }
}

impl Drawing {
    /// Draws the rows of the image data into the frame's, which are `stride` bytes apart.
    fn draw(&mut self, chunks: &mut Chunks, rgba: &mut [u8], stride: usize) -> Result<(), Stop> {
        let Some(expander) = &self.expander else {
            return Err(Stop::Broken("an indexed image without a palette"));
        };
        let ihdr = *chunks.ihdr();
        let distance = ihdr.filter_distance();
        let place = self.place;
        let line_len = place.width as usize * 4;
        while !self.drawn {
            chunks.rest()?;
            let Some((passes, line)) = &mut self.passes else {
                let y = self.row as usize;
                let len = ihdr.row_len(place.width);
                let row = self.data.row(chunks, len, distance, y == 0)?;
                expander.expand(row, &mut rgba[y * stride..][..line_len]);
                chunks.work = chunks.work.saturating_sub(line_len);
                self.row += 1;
                self.drawn = self.row == place.height;
                continue;
            };
            let (pass, at) = line.expect("a line that is left");
            let columns = pass.columns(place.width);
            let row = self
                .data
                .row(chunks, ihdr.row_len(columns), distance, at == 0)?;
            let mut reduced = vec![0; columns as usize * 4];
            expander.expand(row, &mut reduced);
            // SkPngRustCodec draws a pixel over its whole block only where the frame's rows, each of the image's width, lie within the
            // bitmap.
            let blocks = place.x == 0 || place.y + place.height < ihdr.height;
            let (across, down) = if blocks { pass.block() } else { (1, 1) };
            let top = pass.top(at);
            let bottom = (top + down).min(place.height);
            for y in top..bottom {
                let out = &mut rgba[y as usize * stride..][..line_len];
                let out = out.as_chunks_mut::<4>().0;
                for (column, pixel) in reduced.as_chunks::<4>().0.iter().enumerate() {
                    let left = pass.left(column as u32);
                    let right = (left + across).min(place.width);
                    out[left as usize..right as usize].fill(*pixel);
                }
                chunks.work = chunks.work.saturating_sub(line_len);
            }
            *line = passes.next();
            self.drawn = line.is_none();
        }
        // Chrome reads the rest of the image data for its checksums, and a broken one fails the frame, whose rows stay drawn.
        chunks.pass_image_data()
    }
}

#[cfg(test)]
mod tests {
    use crate::crc32::crc32;
    use crate::{End, Goal, decode};

    fn bytes(hex: &str) -> Vec<u8> {
        let digit = |b: u8| (b as char).to_digit(16).expect("a hexadecimal digit") as u8;
        hex.as_bytes()
            .as_chunks::<2>()
            .0
            .iter()
            .map(|[h, l]| digit(*h) << 4 | digit(*l))
            .collect()
    }

    /// Every case of testdata/cases.txt is answered as Chrome answered it, its header alone too.
    #[test]
    fn as_chrome() {
        let mut read = 0;
        for case in include_str!("png/testdata/cases.txt")
            .lines()
            .filter(|l| !l.starts_with('#'))
        {
            let mut fields = case.split(' ');
            let mut field = || fields.next().expect("a field");
            let (name, file, size) = (field(), bytes(field()), field());
            let (_, header, ..) = decode(&file, Goal::Header, usize::MAX);
            let (_, image, rgba, _) = decode(&file, Goal::FirstFrame, usize::MAX);
            assert_eq!(
                header.is_some(),
                image.is_some(),
                "{name}: its header and its frame"
            );
            let Some(image) = image else {
                assert_eq!(size, "none", "{name}");
                continue;
            };
            assert_eq!(format!("{}x{}", image.width, image.height), size, "{name}");
            let pixels = field();
            if pixels != "-" {
                assert_eq!(format!("{:08x}", crc32(&rgba)), pixels, "{name}");
                read += 1;
            }
        }
        assert!(read > 80, "only {read} cases of pixels were read");
    }

    /// A decode in small steps ends as one in a large one does, and rests on the way.
    #[test]
    fn by_steps() {
        for case in include_str!("png/testdata/cases.txt")
            .lines()
            .filter(|l| !l.starts_with('#'))
        {
            let mut fields = case.split(' ');
            let name = fields.next().expect("a name");
            let file = bytes(fields.next().expect("its bytes"));
            let (end, image, rgba, _) = decode(&file, Goal::FirstFrame, usize::MAX);
            let parts = decode(&file, Goal::FirstFrame, 700);
            assert_eq!(
                (&parts.0, &parts.1, &parts.2),
                (&end, &image, &rgba),
                "{name}"
            );
            if end == End::Done {
                assert!(parts.3 >= rgba.len() / 5000, "{name}: {} steps", parts.3);
            }
        }
    }

    /// Cut anywhere, a file is Incomplete and keeps the rows of what is there.
    #[test]
    fn cut_anywhere() {
        let cases = include_str!("png/testdata/cases.txt");
        let whole = cases
            .lines()
            .find(|l| l.starts_with("c6b8i0-0 "))
            .expect("a whole file");
        let file = bytes(whole.split(' ').nth(1).expect("its bytes"));
        let (end, image, full, _) = decode(&file, Goal::FirstFrame, usize::MAX);
        assert_eq!(end, End::Done);
        let height = image.expect("an image").height as usize;
        let mut rows = 0;
        for len in 0..file.len() - 12 {
            let (end, image, rgba, _) = decode(&file[..len], Goal::FirstFrame, usize::MAX);
            assert_eq!(end, End::Incomplete, "cut at {len}");
            let Some(image) = image else { continue };
            let row = image.width as usize * 4;
            let drawn = rgba
                .chunks(row)
                .zip(full.chunks(row))
                .take_while(|(a, b)| a == b)
                .count();
            assert!(
                drawn >= rows,
                "cut at {len}: {drawn} rows, after {rows} of a shorter cut"
            );
            rows = drawn;
        }
        assert_eq!(rows, height, "cut after the image data");
    }
}
