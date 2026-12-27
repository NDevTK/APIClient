//! JPEG, ITU-T T.81, as Blink's JPEGImageReader decodes it with Chromium's libjpeg-turbo 3.1.0: baseline, progressive and lossless,
//! Huffman coded, of up to 8 bits. The scans of an image that has several are read as far as they go, and what is shown is the last
//! whole one, or each after it where the data is damaged.

mod entropy;
mod frame;
mod idct;
mod lossless;
mod markers;
mod samples;
mod smooth;
mod typical;

use std::sync::Arc;
use std::task::Poll;

use crate::color::{self, Conversion};
use crate::{End, Image, Samples, exif, size_fits};
use frame::{Consumed, Frame};
use markers::{Markers, Reached, Stop};
use samples::{Pixels, Space};

/// The scans at which Blink's ProgressMonitor gives an image up.
const MOST_SCANS: u32 = 100;

pub fn is(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0xff, 0xd8, 0xff])
}

/// JPEGImageReader's jstate.
enum At {
    Start,
    /// The rows of the image's one scan.
    Rows,
    /// All there is of several scans is read before the first is shown.
    Several {
        last: Consumed,
        warned: u32,
        first: u32,
    },
    /// The rows of the scan shown.
    Shown,
    /// Up to the scan after the one shown.
    Between,
    Finish,
}

pub struct Reader {
    /// Until the frame is known.
    markers: Option<Markers>,
    frame: Option<Frame>,
    pixels: Option<Pixels>,
    conversions: Vec<Conversion>,
    at: At,
    /// The image's rows the pass has drawn, and the most any has.
    row: usize,
    drawn: usize,
    /// The work done and not yet paid for, and how the decode ended once it is.
    owed: usize,
    ended: Option<End>,
}

impl From<Stop> for End {
    fn from(stop: Stop) -> End {
        match stop {
            Stop::Ended => End::Incomplete,
            Stop::Failed(why) => End::Corrupt(why),
        }
    }
}

impl Reader {
    pub fn new(bytes: Arc<[u8]>) -> Reader {
        Reader {
            markers: Some(Markers::new(bytes)),
            frame: None,
            pixels: None,
            conversions: Vec::new(),
            at: At::Start,
            row: 0,
            drawn: 0,
            owed: 0,
            ended: None,
        }
    }

    /// Reads on up to the first scan.
    pub fn open(&mut self, work: &mut usize) -> Poll<Result<Image, End>> {
        while *work > 0 {
            let markers = self.markers.as_mut().expect("a header read once");
            let before = markers.at;
            let read = markers.read();
            *work = work.saturating_sub(16 + markers.at - before);
            match read {
                Ok(Reached::Marker) => (),
                Ok(Reached::End) => {
                    return Poll::Ready(Err(End::Corrupt("no image before the EOI")));
                }
                Ok(Reached::Scan(scan)) => {
                    return Poll::Ready(self.header(scan).map_err(End::from));
                }
                Err(stop) => return Poll::Ready(Err(stop.into())),
            }
        }
        Poll::Pending
    }

    fn header(&mut self, scan: markers::Scan) -> Result<Image, Stop> {
        let markers = self.markers.take().expect("the markers up to the scan");
        let frame = Frame::new(markers, scan)?;
        self.pixels = Some(Pixels::new(&frame)?);
        let (width, height) = (frame.width as u32, frame.height as u32);
        if !size_fits(width, height) {
            return Err(Stop::Failed("a size Chrome does not decode"));
        }
        let exif = metadata(&frame.markers);
        let image = Image {
            width,
            height,
            exif,
            density_corrected: exif.density_corrected(width, height),
            frames: 1,
            plays: 1,
            is_multiplied: false,
        };
        self.frame = Some(frame);
        Ok(image)
    }

    /// The conversions of what was drawn, `drawn` rows, to sRGB.
    pub fn to_srgb(&self) -> &[Conversion] {
        &self.conversions
    }

    pub fn drawn(&self) -> usize {
        self.drawn
    }

    /// Draws on into the picture's `width * height` pixels of four bytes, zero at first. A row of MCUs may be more than the work given,
    /// and is paid for by the calls after.
    pub fn draw(&mut self, work: &mut usize, rgba: &mut [u8]) -> Poll<End> {
        loop {
            let paid = self.owed.min(*work);
            *work -= paid;
            self.owed -= paid;
            if self.owed > 0 {
                return Poll::Pending;
            }
            if let Some(end) = self.ended {
                return Poll::Ready(end);
            }
            if *work == 0 {
                return Poll::Pending;
            }
            self.ended = match self.go(rgba) {
                Ok(done) => done.then_some(End::Done),
                Err(stop) => Some(stop.into()),
            };
            let made = self.frame.as_mut().map(|f| std::mem::take(&mut f.made));
            self.owed = 16 + made.unwrap_or_default();
        }
    }

    /// JPEGImageReader::Decode a part further: true at its end.
    fn go(&mut self, rgba: &mut [u8]) -> Result<bool, Stop> {
        let f = self.frame.as_mut().expect("a header read");
        let pixels = self.pixels.as_mut().expect("a header read");
        self.at = match &mut self.at {
            At::Start => {
                self.conversions = profile(&f.markers, pixels.space());
                pixels.begin(f)?;
                let warned = f.markers.corrupt;
                f.start()?;
                if f.several {
                    let first = if f.all_seen() { f.scans } else { 0 };
                    At::Several {
                        last: Consumed::Row,
                        warned,
                        first,
                    }
                } else {
                    f.show(1);
                    At::Rows
                }
            }
            At::Several {
                last,
                warned,
                first,
            } => {
                /* What libjpeg warns of within a run of markers is heard after it. */
                if *last == Consumed::Marker || f.markers.corrupt == *warned {
                    let read = f.consume();
                    if read != Ok(Consumed::Marker)
                        && read != Ok(Consumed::Row)
                        && *first == 0
                        && f.all_seen()
                    {
                        *first = f.scans;
                    }
                    match read {
                        Ok(Consumed::End) => *last = Consumed::End,
                        Ok(reached) => {
                            *last = reached;
                            return Ok(false);
                        }
                        Err(Stop::Ended) => (),
                        Err(failed) => return Err(failed),
                    }
                }
                if *first == 0 {
                    return Err(Stop::Ended);
                }
                /* The scan still coming is not the first shown where one before it is whole. */
                let coming = f.scans > *first && *last != Consumed::End;
                f.show(f.scans - u32::from(coming));
                At::Shown
            }
            At::Rows | At::Shown => {
                if f.scans >= MOST_SCANS {
                    return Err(Stop::Failed("a hundred scans"));
                }
                f.output_row()?;
                /* The last rows of samples wait for those beside them. */
                let groups = f.out_row * f.unit;
                let ready = if f.out_row == f.mcus {
                    f.height
                } else {
                    (groups - usize::from(pixels.context())) * f.max_v
                };
                let stride = f.width * 4;
                for (y, row) in
                    (self.row..ready).zip(rgba[self.row * stride..].chunks_exact_mut(stride))
                {
                    pixels.row(f, y, row);
                }
                f.made += (ready - self.row) * stride;
                self.row = ready;
                self.drawn = self.drawn.max(ready);
                match (&self.at, ready == f.height) {
                    (_, false) => return Ok(false),
                    (At::Rows, _) => At::Finish,
                    _ => At::Between,
                }
            }
            At::Between if !f.ended && f.scans <= f.shown => {
                f.consume()?;
                return Ok(false);
            }
            At::Between if f.ended && f.scans == f.shown => At::Finish,
            At::Between => {
                f.show(f.scans);
                self.row = 0;
                At::Shown
            }
            At::Finish if f.ended => return Ok(true),
            At::Finish => {
                f.consume()?;
                return Ok(false);
            }
        };
        Ok(false)
    }
}

/// The EXIF fields of the first APP1 that has any: SkJpegMetadataDecoderImpl::getExifMetadata.
fn metadata(markers: &Markers) -> exif::Exif {
    let mut kept = markers.kept.iter().filter(|(app, _)| *app == 1);
    let data = kept.find_map(|(_, at)| {
        let data = markers.slice(at.clone()).strip_prefix(b"Exif\0")?;
        data.get(1..).filter(|d| !d.is_empty())
    });
    data.map(exif::parse).unwrap_or_default()
}

/// The conversion to sRGB by the ICC profile the APP2s hold in parts: getICCProfileData's read_metadata, and the kinds of profile
/// JPEGImageReader takes.
fn profile(markers: &Markers, space: Space) -> Vec<Conversion> {
    let mut parts: Vec<Option<&[u8]>> = Vec::new();
    for (_, at) in markers.kept.iter().filter(|(app, _)| *app == 2) {
        let Some([nth, of, part @ ..]) = markers.slice(at.clone()).strip_prefix(b"ICC_PROFILE\0")
        else {
            continue;
        };
        if part.is_empty() {
            continue;
        }
        let (nth, of) = (usize::from(*nth), usize::from(*of));
        if parts.is_empty() {
            parts.resize(of, None);
        }
        let whole = parts.len();
        let place = nth.checked_sub(1).and_then(|n| parts.get_mut(n));
        match place {
            Some(place @ None) if of == whole => *place = Some(part),
            _ => return Vec::new(),
        }
        if parts.iter().all(Option::is_some) {
            break;
        }
    }
    let Some(whole) = parts.into_iter().collect::<Option<Vec<_>>>() else {
        return Vec::new();
    };
    let samples = match space {
        Space::Cmyk | Space::Ycck => Samples::Cmyk,
        Space::Grey => Samples::Grey,
        Space::Rgb | Space::Ycc => Samples::Rgb,
    };
    color::of_icc(&whole.concat(), samples)
}

#[cfg(test)]
mod tests {
    use crate::crc32::crc32;
    use crate::{End, Goal, decode};

    fn cases() -> impl Iterator<Item = (&'static str, Vec<u8>, String)> {
        let digit = |b: u8| (b as char).to_digit(16).expect("a hexadecimal digit") as u8;
        let lines = include_str!("jpeg/testdata/cases.txt").lines();
        lines.filter(|l| !l.starts_with('#')).map(move |l| {
            let (name, rest) = l.split_once(' ').expect("a name");
            let (hex, answer) = rest.split_once(' ').expect("the file");
            let bytes = hex.as_bytes().as_chunks::<2>().0.iter();
            let file = bytes.map(|[h, l]| digit(*h) << 4 | digit(*l)).collect();
            (name, file, answer.to_owned())
        })
    }

    fn answer(file: &[u8], work: usize) -> String {
        match decode(file, Goal::FirstFrame, work) {
            (_, Some(i), rgba, _) => format!("{}x{} {:08x}", i.width, i.height, crc32(&rgba)),
            _ => "none".to_owned(),
        }
    }

    /// Every case is answered as Chrome answered it, in one step and in many.
    #[test]
    fn as_chrome() {
        let mut read = 0;
        for (name, file, chrome) in cases() {
            assert_eq!(answer(&file, usize::MAX), chrome, "{name}");
            assert_eq!(answer(&file, 300), chrome, "{name}, by steps");
            read += 1;
        }
        assert!(read > 80, "only {read} cases were read");
    }

    /// Cut anywhere, a file of one scan keeps the rows there is the data of, and those alone.
    #[test]
    fn cut_anywhere() {
        let whole = |(_, file, _): &(_, Vec<u8>, _)| {
            decode(file, Goal::FirstFrame, usize::MAX).0 == End::Done && file.contains(&0xc0)
        };
        let (_, file, _) = cases().find(whole).expect("a whole file");
        let full = decode(&file, Goal::FirstFrame, usize::MAX).2;
        for len in 0..file.len() - 2 {
            let (end, image, rgba, _) = decode(&file[..len], Goal::FirstFrame, usize::MAX);
            assert_eq!(end, End::Incomplete, "cut at {len}");
            let Some(image) = image else { continue };
            let row = image.width as usize * 4;
            let drawn = rgba.chunks(row).take_while(|r| r[3] == 255).count();
            assert!(rgba[drawn * row..].iter().all(|b| *b == 0), "cut at {len}");
        }
        assert!(full.iter().skip(3).step_by(4).all(|a| *a == 255));
    }
}
