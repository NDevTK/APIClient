//! RFC 9649 §2 "WebP Container Specification", as libwebp's demux.c reads it.

use std::ops::Range;

use super::lossless;
use crate::animation::{Disposal, Frame, Place};

/// The bits of `VP8X`: animation, XMP, Exif, alpha and the colour profile.
const ANIMATED: u8 = 0x02;
const ALPHA: u8 = 0x10;
const PROFILE: u8 = 0x20;
const FLAGS: u8 = 0x3E;

const MOST: u32 = u32::MAX - 8 - 1;

/// The bitstream of a picture and that of its alpha channel, by their places in the file.
#[derive(Clone, Debug)]
pub struct Picture {
    pub size: [u32; 2],
    pub is_lossless: bool,
    pub data: Range<usize>,
    pub alpha: Option<Range<usize>>,
    /// Whether it says to have an alpha channel.
    pub has_alpha: bool,
}

#[derive(Debug)]
pub struct Container {
    pub size: [u32; 2],
    pub has_alpha: bool,
    pub is_animated: bool,
    pub plays: u32,
    pub profile: Option<Range<usize>>,
    /// Whether the file ends before its last chunk does.
    pub is_cut: bool,
    pub pictures: Vec<(Frame, Picture)>,
}

/// Why a file is read no further.
enum Stop {
    /// It ends here, and says to be longer.
    Cut,
    Damaged,
}

struct Reader<'b> {
    bytes: &'b [u8],
    at: usize,
    /// Where the file says to end, or the chunk whose own chunks are read.
    end: usize,
}

struct Chunk {
    name: [u8; 4],
    /// The place of its data as far as they are there, without the padding behind them.
    data: Range<usize>,
    is_cut: bool,
}

impl<'b> Reader<'b> {
    fn number(&mut self, count: usize) -> Result<u32, Stop> {
        let of = self.bytes.get(self.at..self.at + count).ok_or(Stop::Cut)?;
        self.at += count;
        Ok(of
            .iter()
            .rev()
            .fold(0, |all, byte| all << 8 | u32::from(*byte)))
    }

    /// The next chunk. The reader stands behind it.
    fn chunk(&mut self) -> Result<Chunk, Stop> {
        let name = self.number(4)?.to_le_bytes();
        let size = self.number(4)?;
        let padded = size as usize + (size & 1) as usize;
        if size > MOST || padded > self.end.saturating_sub(self.at) {
            return Err(Stop::Damaged);
        }
        let from = self.at;
        self.at += padded;
        let there = self.bytes.len();
        Ok(Chunk {
            name,
            data: from..(from + size as usize).min(there),
            is_cut: self.at > there,
        })
    }

    /// The data of a chunk that has to be whole.
    fn within(&self, chunk: &Chunk) -> Reader<'b> {
        Reader {
            bytes: &self.bytes[..chunk.data.end],
            at: chunk.data.start,
            end: chunk.data.end,
        }
    }
}

/// RFC 6386 §9.1 "Uncompressed Data Chunk": the size of a key frame.
fn lossy_size(bytes: &[u8]) -> Option<[u32; 2]> {
    let head: &[u8; 10] = bytes.first_chunk()?;
    let tag = u32::from_le_bytes([head[0], head[1], head[2], 0]);
    let (is_key, profile, is_shown, first) =
        (tag & 1 == 0, tag >> 1 & 7, tag >> 4 & 1 == 1, tag >> 5);
    let size = [[head[6], head[7]], [head[8], head[9]]];
    let size = size.map(|side| u32::from(u16::from_le_bytes(side) & 0x3FFF));
    let is_good = is_key
        && profile <= 3
        && is_shown
        && head[3..6] == [0x9D, 0x01, 0x2A]
        && (first as usize) < bytes.len()
        && !size.contains(&0);
    is_good.then_some(size)
}

impl Reader<'_> {
    /// An image: its alpha channel, if it has one of its own, and its bitstream, and whether that is cut. The chunks behind it stay.
    fn picture(&mut self) -> Result<(Picture, bool), Stop> {
        let mut alpha = None;
        loop {
            let chunk = self.chunk()?;
            let bytes = &self.bytes[chunk.data.clone()];
            // libwebp reads a picture's bits as far as the padding goes.
            let data = chunk.data.start..self.at.min(self.bytes.len());
            match &chunk.name {
                b"ALPH" if chunk.is_cut => return Err(Stop::Cut),
                b"ALPH" if alpha.is_none() => alpha = Some(chunk.data),
                b"VP8 " => {
                    let why = if chunk.is_cut && bytes.len() < 10 {
                        Stop::Cut
                    } else {
                        Stop::Damaged
                    };
                    let size = lossy_size(bytes).ok_or(why)?;
                    let picture = Picture {
                        size,
                        is_lossless: false,
                        data,
                        has_alpha: alpha.is_some(),
                        alpha,
                    };
                    return Ok((picture, chunk.is_cut));
                }
                b"VP8L" if alpha.is_none() => {
                    let why = if chunk.is_cut && bytes.len() < 5 {
                        Stop::Cut
                    } else {
                        Stop::Damaged
                    };
                    let (size, has_alpha) = lossless::header(bytes).ok_or(why)?;
                    let picture = Picture {
                        size,
                        is_lossless: true,
                        data,
                        has_alpha,
                        alpha,
                    };
                    return Ok((picture, chunk.is_cut));
                }
                _ => return Err(Stop::Damaged),
            }
        }
    }
}

/// A picture that is all of the image.
fn alone(picture: Picture) -> (Frame, Picture) {
    let [width, height] = picture.size;
    let place = Place {
        x: 0,
        y: 0,
        width,
        height,
    };
    let frame = Frame {
        place,
        duration_ms: 0,
        disposal: Disposal::Keep,
        over: false,
    };
    (frame, picture)
}

pub fn is(bytes: &[u8]) -> bool {
    bytes.starts_with(b"RIFF") && bytes.get(8..14) == Some(b"WEBPVP")
}

impl Container {
    /// None for a file that is damaged, or that is cut before there is anything of a picture.
    pub fn read(bytes: &[u8]) -> Option<Container> {
        let size = bytes.get(4..8)?.first_chunk()?;
        let size = Some(u32::from_le_bytes(*size)).filter(|size| (8..=MOST).contains(size))?;
        let end = size as usize + 8;
        // What stands behind the file's own end is not looked at.
        let bytes = &bytes[..end.min(bytes.len())];
        let mut from = Reader { bytes, at: 12, end };
        let mut all = Container {
            size: [0; 2],
            has_alpha: false,
            is_animated: false,
            plays: 1,
            profile: None,
            is_cut: false,
            pictures: Vec::new(),
        };
        let is_simple = bytes.get(12..16)? != b"VP8X";
        let read = if is_simple {
            from.picture().map(|(picture, is_cut)| {
                (all.size, all.has_alpha) = (picture.size, picture.has_alpha);
                all.pictures = vec![alone(picture)];
                // What stands behind the picture has a name and a size at least.
                all.is_cut = is_cut || from.at != end && bytes.len() - from.at < 8;
            })
        } else {
            all.extended(&mut from)
        };
        match read {
            Err(Stop::Damaged) => return None,
            Err(Stop::Cut) => all.is_cut = true,
            Ok(()) => {}
        }
        (!all.pictures.is_empty()).then_some(all)
    }

    /// §2.7 "Extended File Format".
    fn extended(&mut self, from: &mut Reader<'_>) -> Result<(), Stop> {
        let head = from.chunk()?;
        if head.is_cut {
            return Err(Stop::Cut);
        }
        let mut of = from.within(&head);
        if head.data.len() < 10 {
            return Err(Stop::Damaged);
        }
        let flags = of.number(4)?.to_le_bytes()[0];
        let size = [of.number(3)? + 1, of.number(3)? + 1];
        let has = |flag: u8| flags & flag != 0;
        if flags & !FLAGS != 0 || u64::from(size[0]) * u64::from(size[1]) >= 1 << 32 {
            return Err(Stop::Damaged);
        }
        (self.size, self.has_alpha, self.is_animated) = (size, has(ALPHA), has(ANIMATED));
        let mut is_begun = false;
        loop {
            let at = from.at;
            let chunk = from.chunk()?;
            match &chunk.name {
                b"VP8X" => return Err(Stop::Damaged),
                b"ALPH" | b"VP8 " | b"VP8L" => {
                    if self.is_animated || is_begun || !self.pictures.is_empty() {
                        return Err(Stop::Damaged);
                    }
                    from.at = at;
                    let (mut picture, is_cut) = from.picture()?;
                    if picture.size != size {
                        return Err(Stop::Damaged);
                    }
                    picture.alpha.take_if(|_| !self.has_alpha);
                    self.pictures.push(alone(picture));
                    if is_cut {
                        return Err(Stop::Cut);
                    }
                }
                b"ANIM" if chunk.data.len() < 6 && !chunk.is_cut => return Err(Stop::Damaged),
                b"ANMF" if !is_begun => return Err(Stop::Damaged),
                b"ANMF" => {
                    let picture = Container::frame(from.within(&chunk), size)?;
                    if self.is_animated {
                        self.pictures.push(picture);
                    }
                    if chunk.is_cut {
                        return Err(Stop::Cut);
                    }
                }
                _ if chunk.is_cut => return Err(Stop::Cut),
                b"ANIM" if !is_begun => {
                    is_begun = true;
                    let mut of = from.within(&chunk);
                    of.at += 4;
                    self.plays = of.number(2)?;
                }
                b"ICCP" if has(PROFILE) && self.profile.is_none() => {
                    self.profile = Some(chunk.data)
                }
                _ => {}
            }
            if from.at == from.end {
                return Ok(());
            }
        }
    }

    /// §2.7.1.1 "Animation": a frame of an image of this size, which `of` has the chunk's data of. What follows its picture there is not
    /// looked at.
    fn frame(mut of: Reader<'_>, size: [u32; 2]) -> Result<(Frame, Picture), Stop> {
        let mut number = || of.number(3);
        let [x, y] = [number()? * 2, number()? * 2];
        let [width, height, duration_ms] = [number()? + 1, number()? + 1, number()?];
        let flags = of.number(1)?;
        let (picture, _) = of.picture()?;
        let is_inside = x + width <= size[0] && y + height <= size[1];
        if picture.size != [width, height] || !is_inside {
            return Err(Stop::Damaged);
        }
        let place = Place {
            x,
            y,
            width,
            height,
        };
        let frame = Frame {
            place,
            duration_ms,
            disposal: if flags & 1 == 1 {
                Disposal::Clear
            } else {
                Disposal::Keep
            },
            over: flags & 2 == 0,
        };
        Ok((frame, picture))
    }
}
