//! AVIF ("AV1 Image File Format" 1.1), as Chrome 159 reads it: a file whose boxes are damaged is no image, and one whose picture is
//! damaged or cut has a size and shows nothing.
//!
//! Residual. Not covered: a picture in layers, one whose coded size is not its own, and the frames of an animation behind the
//! first. The next diff builds: AV1's inter prediction, with which the frames follow each other. Absence shows as: a picture that
//! is broken where Chrome shows it, and an animation that stands still.

use std::ops::Range;
use std::sync::Arc;
use std::task::{Poll, ready};

mod boxes;
mod items;
mod properties;
mod rgb;
mod tracks;

use crate::animation::{Frame, Place};
use crate::av1::{self, Fault};
use crate::exif::Exif;
use crate::{Color, End, Image, Samples, color};
use boxes::Boxes;
use items::{Item, Items};
use properties::{Configuration, Nclx, Properties};

const DAMAGED: End = End::Corrupt("the picture's own bytes");
const NO_PICTURE: End = End::Corrupt("boxes without a picture");

/// Whether a file is one: its brands name it (Blink's AVIFImageDecoder::MatchesAVIFSignature).
pub fn is(bytes: &[u8]) -> bool {
    brands(bytes).is_some_and(|brands| brands.iter().any(|of| of == b"avif" || of == b"avis"))
}

/// The sizes that libavif takes a picture of.
fn is_size(of: &[u32; 2]) -> bool {
    let [width, height] = of.map(u64::from);
    let sides = 1..=32768;
    sides.contains(&width) && sides.contains(&height) && width * height <= 1 << 28
}

/// The major brand, the version that stands behind it, and the compatible ones.
fn brands(bytes: &[u8]) -> Option<&[[u8; 4]]> {
    let of = Boxes::new(bytes).whole().filter(|of| of.name == *b"ftyp")?;
    Some(of.of.rest().as_chunks::<4>().0)
}

/// Bytes with a coded picture among them.
pub type Part = (Arc<[u8]>, Range<usize>);

/// A picture as it is coded: whole, or in tiles that follow each other in rows.
struct Coded {
    parts: Vec<Part>,
    across: usize,
    /// The size of a part, and what its bytes have to be.
    part: [u32; 2],
    of: Configuration,
}

/// What the file says of its picture.
struct Picture {
    size: [u32; 2],
    color: Coded,
    alpha: Option<Coded>,
    is_multiplied: bool,
    properties: Properties,
    frames: u32,
    plays: u32,
    /// The colours that the stream states.
    stated: Option<Nclx>,
    /// Why it cannot be drawn.
    fault: Option<End>,
}

pub struct Reader {
    bytes: Arc<[u8]>,
    of: Option<Picture>,
    to_srgb: Vec<color::Conversion>,
    /// The part that is decoded: whether of the alpha, and which.
    part: (bool, usize),
    decoder: Option<Box<av1::Decoder>>,
    /// The colours and the alpha as far as they are decoded.
    frames: [Option<av1::Frame>; 2],
    /// The rows that are converted.
    row: usize,
    conversion: Option<rgb::Conversion>,
    is_read: bool,
}

impl Reader {
    pub fn new(bytes: Arc<[u8]>) -> Reader {
        Reader {
            bytes,
            of: None,
            to_srgb: Vec::new(),
            part: (false, 0),
            decoder: None,
            frames: [None, None],
            row: 0,
            conversion: None,
            is_read: false,
        }
    }

    pub fn open(&mut self, work: &mut usize) -> Poll<Result<Image, End>> {
        *work = work.saturating_sub(self.bytes.len() / 16 + 64);
        let of = match Picture::read(&self.bytes) {
            Ok(of) => of,
            Err(end) => return Poll::Ready(Err(end)),
        };
        let [width, height] = of.size;
        let mut stated = Color::default();
        if let Some(at) = &of.properties.profile {
            let icc = &self.bytes[at.clone()];
            if !color::is_of(
                icc,
                if of.color.of.is_mono {
                    Samples::Grey
                } else {
                    Samples::Rgb
                },
            ) {
                return Poll::Ready(Err(End::Corrupt("a colour profile of other samples")));
            }
            stated.icc = Some(icc.to_vec());
        } else {
            match cicp(of.properties.nclx.or(of.stated)) {
                Ok(cicp) => stated.cicp = cicp,
                Err(end) => return Poll::Ready(Err(end)),
            }
        }
        self.to_srgb = color::to_srgb(&stated, of.color.of.is_mono);
        let image = Image {
            width,
            height,
            exif: Exif {
                orientation: of.properties.orientation(),
                ..Exif::default()
            },
            is_multiplied: of.alpha.is_some(),
            frames: of.frames,
            plays: of.plays,
            ..Image::default()
        };
        self.of = Some(of);
        Poll::Ready(Ok(image))
    }

    /// The first picture. Those behind it are not read.
    pub fn next_frame(&mut self) -> Poll<Result<Frame, End>> {
        let of = self.of.as_ref().expect("an open reader");
        if std::mem::replace(&mut self.is_read, true) {
            return Poll::Ready(Err(End::Done));
        }
        if let Some(end) = of.fault {
            return Poll::Ready(Err(end));
        }
        let [width, height] = of.size;
        Poll::Ready(Ok(Frame {
            place: Place {
                x: 0,
                y: 0,
                width,
                height,
            },
            duration_ms: 0,
            disposal: Default::default(),
            over: false,
        }))
    }

    /// Draws the picture into `rgba`.
    pub fn draw(&mut self, work: &mut usize, rgba: &mut [u8], stride: usize) -> Poll<End> {
        let end = ready!(self.goes_on(work, rgba, stride));
        self.frames = [None, None];
        Poll::Ready(end)
    }

    fn goes_on(&mut self, work: &mut usize, rgba: &mut [u8], stride: usize) -> Poll<End> {
        let of = self.of.as_ref().expect("an open reader");
        let [width, height] = of.size.map(|side| side as usize);
        while self.conversion.is_none() {
            let (is_alpha, next) = self.part;
            let coded = match (is_alpha, &of.alpha) {
                (false, _) => &of.color,
                (true, Some(alpha)) => alpha,
                (true, None) => {
                    let color = self.frames[0].as_ref().expect("the colours").color;
                    self.conversion = rgb::Conversion::new(color, of.properties.nclx);
                    if self.conversion.is_none() {
                        return Poll::Ready(End::Corrupt("a matrix Chrome does not draw"));
                    }
                    break;
                }
            };
            let (bytes, place) = &coded.parts[next];
            let decoder = self.decoder.get_or_insert_with(|| {
                let size = coded.part.map(|side| side as usize);
                Box::new(av1::Decoder::new(bytes.clone(), place.clone(), size))
            });
            let frame = match ready!(decoder.step(work)) {
                Ok(frame) if coded.of.is(&frame.color, is_alpha) => frame,
                Ok(_) => return Poll::Ready(DAMAGED),
                Err(fault) => return Poll::Ready(end(fault)),
            };
            self.decoder = None;
            let whole = &mut self.frames[usize::from(is_alpha)];
            if !coded.joins(whole, frame, next, [width, height]) {
                return Poll::Ready(DAMAGED);
            }
            self.part = match next + 1 < coded.parts.len() {
                true => (is_alpha, next + 1),
                false if is_alpha => {
                    let color = self.frames[0].as_ref().expect("the colours").color;
                    self.conversion = rgb::Conversion::new(color, of.properties.nclx);
                    if self.conversion.is_none() {
                        return Poll::Ready(End::Corrupt("a matrix Chrome does not draw"));
                    }
                    break;
                }
                false => (true, 0),
            };
        }
        let conversion = self.conversion.as_ref().expect("the parts are decoded");
        while self.row < height {
            if *work == 0 {
                return Poll::Pending;
            }
            *work = work.saturating_sub(width * 16);
            let to = &mut rgba[self.row * stride..][..width * 4];
            let to = to.as_chunks_mut::<4>().0;
            let [colors, alpha] = &self.frames;
            let colors = colors.as_ref().expect("the colours");
            conversion.row(colors, alpha.as_ref(), !of.is_multiplied, self.row, to);
            if !self.to_srgb.is_empty() {
                to.iter_mut().for_each(divide);
                for of in &self.to_srgb {
                    of.convert(to.as_flattened_mut());
                }
                to.iter_mut().for_each(multiply);
            } else if of.is_multiplied {
                // The file says so, and a colour in it may be above its alpha all the same.
                to.iter_mut().for_each(within);
            }
            self.row += 1;
        }
        Poll::Ready(End::Done)
    }
}

/// The code points of a picture's colour space for color.rs, as Chrome takes them: none for those that name no space.
fn cicp(of: Option<Nclx>) -> Result<Option<[u8; 4]>, End> {
    let Some(of) = of else {
        return Ok(None);
    };
    let primaries = match of.primaries {
        of @ (0 | 1 | 4..=12 | 22) => of,
        _ => 1,
    };
    let transfer = match of.transfer {
        9..=12 => return Err(End::Corrupt("a transfer function Chrome refuses")),
        16 | 18 => return Err(End::Unbuilt("a picture of a high dynamic range")),
        of @ (0 | 4 | 5 | 7 | 8 | 17) => of,
        // The curves of cameras are taken for sRGB's, as what is not known is.
        _ => 13,
    };
    let is_known = primaries != 0 && transfer != 0 && of.matrix != 12;
    Ok(is_known.then_some([primaries as u8, transfer as u8, 0, 1]))
}

/// The colours of a pixel before they were multiplied by its alpha.
fn divide(pixel: &mut [u8; 4]) {
    let [color @ .., alpha] = pixel;
    let alpha = u32::from(*alpha);
    for part in color {
        let whole = (u32::from(*part) * 255 + alpha / 2).checked_div(alpha);
        *part = whole.unwrap_or(0).min(255) as u8;
    }
}

/// The colours of a pixel, none of them above its alpha.
pub fn within(pixel: &mut [u8; 4]) {
    let [color @ .., alpha] = pixel;
    color
        .iter_mut()
        .for_each(|part| *part = (*part).min(*alpha));
}

fn multiply(pixel: &mut [u8; 4]) {
    let [color @ .., alpha] = pixel;
    for part in color {
        *part = ((u32::from(*part) * u32::from(*alpha) + 127) / 255) as u8;
    }
}

fn end(of: Fault) -> End {
    match of {
        Fault::Cut => End::Incomplete,
        Fault::Broken(why) => End::Corrupt(why),
        Fault::Unbuilt(what) => End::Unbuilt(what),
    }
}

impl Configuration {
    /// Whether a stream's samples are as this says.
    fn is(&self, color: &av1::Color, is_alpha: bool) -> bool {
        // Of a picture that is alpha luma alone is read.
        self.depth == color.depth
            && (is_alpha
                || self.is_mono == color.is_mono
                    && (self.is_mono || self.subsampling == color.subsampling))
    }
}

impl Coded {
    /// Puts a part's frame in its place of the whole, which is `size` wide and high. False is one of other samples.
    fn joins(
        &self,
        whole: &mut Option<av1::Frame>,
        of: av1::Frame,
        number: usize,
        size: [usize; 2],
    ) -> bool {
        if self.parts.len() == 1 {
            *whole = Some(of);
            return true;
        }
        let by = |plane: usize| {
            if plane > 0 {
                of.color.subsampling
            } else {
                [0, 0]
            }
        };
        let whole = whole.get_or_insert_with(|| av1::Frame {
            planes: (0..of.planes.len())
                .map(|plane| {
                    let [x, y] = by(plane);
                    let (width, height) = (size[0].div_ceil(1 << x), size[1].div_ceil(1 << y));
                    av1::Plane {
                        samples: vec![0; width * height],
                        stride: width,
                        width,
                        height,
                    }
                })
                .collect(),
            color: of.color,
        });
        if whole.color != of.color {
            return false;
        }
        for (plane, (to, from)) in whole.planes.iter_mut().zip(&of.planes).enumerate() {
            let [x, y] = by(plane);
            let left = (number % self.across * self.part[0] as usize) >> x;
            let top = (number / self.across * self.part[1] as usize) >> y;
            let width = from.width.min(to.width - left);
            for row in 0..from.height.min(to.height - top) {
                let at = (top + row) * to.stride + left;
                to.samples[at..at + width].copy_from_slice(&from.row(row)[..width]);
            }
        }
        true
    }
}

impl Picture {
    fn read(file: &Arc<[u8]>) -> Result<Picture, End> {
        let (mut items, mut tracks) = (None, None);
        let mut of = Boxes::new(file);
        // What is behind the boxes that are read may be cut.
        while let Some((of, is_cut)) = of.next() {
            match &of.name {
                b"meta" if !is_cut => items = Some(Items::read(of.of).ok_or(NO_PICTURE)?),
                b"moov" if !is_cut => tracks = Some(tracks::read(of.of).ok_or(NO_PICTURE)?),
                _ => (),
            }
        }
        let brands = brands(file).unwrap_or_default();
        let is_animated = brands.first() == Some(b"avis");
        // What a brand promises has to be there.
        if brands.contains(b"avif") && items.is_none()
            || brands.contains(b"avis") && tracks.is_none()
        {
            return Err(NO_PICTURE);
        }
        let of = match (tracks, items) {
            (Some(tracks), _) if is_animated => Picture::of_tracks(file, tracks),
            (_, Some(items)) => Picture::of_items(file, &items),
            _ => None,
        };
        let mut of = of.ok_or(NO_PICTURE)?;
        for coded in [Some(&of.color), of.alpha.as_ref()].into_iter().flatten() {
            let head = coded
                .parts
                .first()
                .and_then(|(bytes, place)| av1::head(&bytes[place.clone()]));
            if let Some(what) = head.as_ref().and_then(|head| head.unbuilt(coded.part)) {
                return Err(End::Unbuilt(what));
            }
            of.stated = of.stated.or(head.map(|head| Nclx::of(&head.color)));
        }
        Ok(of)
    }

    fn of_items(file: &Arc<[u8]>, items: &Items) -> Option<Picture> {
        let primary = items.all.get(&items.primary)?;
        let size = primary.properties.size.filter(is_size)?;
        let mut fault = None;
        let color = Coded::of_item(file, items, primary, size, &mut fault)?;
        let (mut alpha, mut is_multiplied) = (None, false);
        if let Some((id, of)) = items.alpha_of(items.primary) {
            let own = of.properties.size.filter(is_size)?;
            if own != size {
                fault = fault.or(Some(DAMAGED));
            }
            alpha = Some(Coded::of_item(file, items, of, own, &mut fault)?);
            is_multiplied = primary.multiplied_by == Some(id);
        } else if primary.kind == *b"grid" {
            // Its tiles may have an alpha each.
            let own = primary
                .parts
                .iter()
                .map(|part| items.alpha_of(*part).map(|(id, _)| id));
            if let Some(parts) = own.collect::<Option<Vec<u32>>>() {
                let across = color.across;
                alpha = Some(Coded::of_tiles(
                    file, items, &parts, across, size, &mut fault,
                )?);
            }
        }
        Some(Picture {
            size: primary.properties.shown(size).unwrap_or(size),
            color,
            alpha,
            is_multiplied,
            properties: primary.properties.clone(),
            frames: 1,
            plays: 1,
            stated: None,
            fault,
        })
    }

    fn of_tracks(
        file: &Arc<[u8]>,
        (color, alpha): (tracks::Track, Option<tracks::Track>),
    ) -> Option<Picture> {
        let mut fault = None;
        let mut coded = |of: &tracks::Track| {
            let place = of.first()?;
            if place.end > file.len() {
                fault = Some(End::Incomplete);
            }
            Some(Coded {
                parts: vec![(
                    file.clone(),
                    place.start.min(file.len())..place.end.min(file.len()),
                )],
                across: 1,
                part: of.size,
                of: of.properties.configuration?,
            })
        };
        let (colors, alphas) = (coded(&color)?, alpha.as_ref().map(&mut coded));
        let is_multiplied = matches!(&alpha, Some(alpha) if color.multiplied_by == Some(alpha.id));
        Some(Picture {
            size: Some(color.size).filter(is_size)?,
            color: colors,
            alpha: match alphas {
                Some(alpha) => Some(alpha?),
                None => None,
            },
            is_multiplied,
            frames: color.samples,
            plays: if color.repeats { 0 } else { 1 },
            properties: color.properties,
            stated: None,
            fault,
        })
    }
}

impl Coded {
    /// The picture of an item, `size` wide and high. None is one of a kind Chrome reads no picture from.
    fn of_item(
        file: &Arc<[u8]>,
        items: &Items,
        item: &Item,
        size: [u32; 2],
        fault: &mut Option<End>,
    ) -> Option<Coded> {
        if item.properties.is_strange {
            return None;
        }
        match &item.kind {
            b"av01" => {
                let of = item.properties.configuration?;
                if item.properties.depth.is_some_and(|depth| depth != of.depth) {
                    return None;
                }
                let mut parts = Vec::new();
                match items.bytes(file, item)? {
                    Ok(part) => parts.push(part),
                    Err(()) => *fault = Some(End::Incomplete),
                }
                Some(Coded {
                    parts,
                    across: 1,
                    part: size,
                    of,
                })
            }
            b"grid" => {
                let (bytes, place) = items.bytes(file, item)?.ok()?;
                let mut of = Boxes::new(&bytes[place]);
                let (version, flags) = (of.u8()?, of.u8()?);
                let [down, across] = [of.u8()?, of.u8()?].map(|count| usize::from(count) + 1);
                let long = if flags & 1 == 1 { 4 } else { 2 };
                let whole = [of.number(long)? as u32, of.number(long)? as u32];
                if version != 0 || whole != size || item.parts.len() != across * down {
                    return None;
                }
                Coded::of_tiles(file, items, &item.parts, across, size, fault)
            }
            _ => None,
        }
    }

    /// The picture that items are the tiles of, `across` of them in a row.
    fn of_tiles(
        file: &Arc<[u8]>,
        items: &Items,
        tiles: &[u32],
        across: usize,
        size: [u32; 2],
        fault: &mut Option<End>,
    ) -> Option<Coded> {
        let first = items.all.get(tiles.first()?)?;
        let part = first.properties.size.filter(is_size)?;
        let mut coded = Coded {
            parts: Vec::with_capacity(tiles.len()),
            across,
            part,
            of: first.properties.configuration?,
        };
        for number in tiles {
            let of = items.all.get(number).filter(|of| of.kind == *b"av01")?;
            let own = Coded::of_item(file, items, of, of.properties.size?, fault)?;
            if own.part != part || own.of != coded.of {
                *fault = Some(DAMAGED);
            }
            coded.parts.extend(own.parts);
        }
        // ISO/IEC 23000-22 §7.3.11.4.2: tiles of 64 samples or more, whose last row and column are needed.
        let halves = if coded.of.is_mono {
            [0, 0]
        } else {
            coded.of.subsampling
        };
        let is_even = |i: usize| (part[i] | size[i]) & u32::from(halves[i]) == 0;
        let fits = |i: usize, count: usize| {
            let (part, size, count) = (u64::from(part[i]), u64::from(size[i]), count as u64);
            part >= 64 && part * count >= size && part * (count - 1) < size
        };
        let down = tiles.len() / across;
        if !(fits(0, across) && fits(1, down) && is_even(0) && is_even(1)) {
            *fault = fault.or(Some(DAMAGED));
        }
        Some(coded)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn as_chrome() {
        crate::as_chrome(include_str!("avif/testdata/cases.txt"));
    }
}
