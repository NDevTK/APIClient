//! AV1 (the AV1 Bitstream & Decoding Process Specification, version 1.0.0 with errata 1): the first frame that a stream shows, as
//! a picture in AVIF is one.
//!
//! A decode goes by steps: a superblock of a tile, and a part of each filter behind them. Everything a stream states about its
//! sizes is held against the size its container gave before anything is made for it.

use std::ops::Range;
use std::sync::Arc;
use std::task::{Poll, ready};

mod bits;
mod cdef;
mod cdfs;
mod copy;
mod deblock;
mod defaults;
mod gaussian;
mod grain;
mod header;
mod intra;
mod modes;
mod palette;
mod picture;
mod quantizers;
mod residual;
mod restoration;
mod scan;
mod sequence;
mod size;
mod superres;
mod symbols;
mod tile;
mod transform;

use bits::Bits;
use header::{Header, Stated};
use picture::Picture;
pub use picture::Plane;
pub use sequence::Color;
use sequence::Sequence;
use tile::{Decoding, Tile};

/// A decoded frame.
#[derive(Clone, Debug)]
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

const HEADERS: Fault = Fault::Broken("AV1's headers");

/// The kinds of OBU, by the numbers of §6.2.2 "OBU header semantics".
const SEQUENCE_HEADER: u32 = 1;
const FRAME_HEADER: u32 = 3;
const TILE_GROUP: u32 = 4;
const FRAME: u32 = 6;

/// What a stream's headers state.
pub struct Head {
    pub color: Color,
    /// Whether a frame has layers of several sizes.
    is_layered: bool,
    /// The first frame's size. None is one that is no picture by itself.
    size: Option<[usize; 2]>,
}

impl Head {
    /// What is not built of a picture that is to be `size` wide and high.
    pub fn unbuilt(&self, size: [u32; 2]) -> Option<&'static str> {
        match self.size {
            _ if self.is_layered => Some("a picture in layers"),
            None => Some("a frame that is made of others"),
            Some(own) if own != size.map(|side| side as usize) => {
                Some("a picture that is coded in another size than its own")
            }
            Some(_) => None,
        }
    }
}

/// The kind of the OBU at a place and where its content is.
struct Unit {
    kind: u32,
    /// The temporal and the spatial layer, where it says them.
    layer: Option<[u32; 2]>,
    content: Range<usize>,
}

/// open_bitstream_unit's own header.
fn unit(of: &[u8]) -> Result<Unit, Fault> {
    let mut bits = Bits::new(of);
    let mut head = || {
        let is_forbidden = bits.flag()?;
        let kind = bits.f(4)?;
        let [has_extension, has_size, _] = [bits.flag()?, bits.flag()?, bits.flag()?];
        let layer = match has_extension {
            true => Some([bits.f(3)?, bits.f(2)?]),
            false => None,
        };
        bits.at = bits.byte() * 8;
        let size = match has_size {
            true => bits.leb128()? as usize,
            false => of.len() - bits.byte(),
        };
        let start = bits.byte();
        Some((is_forbidden, kind, layer, start..start.checked_add(size)?))
    };
    let (is_forbidden, kind, layer, content) = head().ok_or(Fault::Cut)?;
    match (is_forbidden, content.end <= of.len()) {
        (true, _) => Err(HEADERS),
        (_, false) => Err(Fault::Cut),
        _ => Ok(Unit {
            kind,
            layer,
            content,
        }),
    }
}

/// Reads as far as the first frame's header. None are bytes that are damaged before that.
pub fn head(mut of: &[u8]) -> Option<Head> {
    let mut sequence = None;
    while !of.is_empty() {
        let Unit {
            kind,
            layer,
            content,
        } = unit(of).ok()?;
        let mut bits = Bits::new(&of[content.clone()]);
        match (kind, &sequence) {
            (SEQUENCE_HEADER, _) => sequence = Some(Sequence::read(&mut bits)?),
            (FRAME_HEADER | FRAME, Some(sequence)) => {
                let size =
                    match header::read(&mut bits, sequence, layer.unwrap_or_default()).ok()? {
                        Stated::Frame(header) => Some([header.upscaled_width, header.height]),
                        Stated::Other => None,
                    };
                return Some(Head {
                    color: sequence.color,
                    is_layered: sequence.is_layered(),
                    size,
                });
            }
            _ => (),
        }
        of = &of[content.end..];
    }
    None
}

pub struct Decoder {
    bytes: Arc<[u8]>,
    /// The OBUs that were not read.
    rest: Range<usize>,
    /// The size the frame has to have.
    size: [usize; 2],
    sequence: Sequence,
    has_sequence: bool,
    /// The frame that is decoded, and where in the bytes each of its tiles is.
    header: Option<Box<Header>>,
    tiles: Vec<Range<usize>>,
    picture: Picture,
    at: At,
    cdef: cdef::Kept,
    edges: [restoration::Edges; 3],
    stripe: restoration::Stripe,
    grain: Option<grain::Synthesis>,
}

enum At {
    Headers,
    Tiles(usize, Option<Box<Tile>>),
    /// A plane's edges across it or not, by rows.
    Deblock(usize, bool, usize),
    /// A plane's rows between its stripes.
    Edges(usize),
    Cdef(usize),
    /// A plane's rows, into another plane.
    Upscale(usize, usize, Plane),
    /// A plane's stripe, by columns of its units.
    Restore(usize, usize, usize),
    Grain(usize),
    Done,
}

impl Decoder {
    /// Of the OBUs in a part of the bytes, for a frame that is `size` wide and high.
    pub fn new(bytes: Arc<[u8]>, part: Range<usize>, size: [usize; 2]) -> Decoder {
        Decoder {
            bytes,
            rest: part,
            size,
            sequence: Sequence::default(),
            has_sequence: false,
            header: None,
            tiles: Vec::new(),
            picture: Picture::default(),
            at: At::Headers,
            cdef: cdef::Kept::default(),
            edges: Default::default(),
            stripe: restoration::Stripe::default(),
            grain: None,
        }
    }

    /// Goes on by about `work` bytes read and made. The frame is given once.
    pub fn step(&mut self, work: &mut usize) -> Poll<Result<Frame, Fault>> {
        loop {
            if *work == 0 {
                return Poll::Pending;
            }
            let done = match &mut self.at {
                At::Headers => {
                    *work = work.saturating_sub(64);
                    match self.unit() {
                        Ok(true) => self.begins(),
                        Ok(false) => continue,
                        Err(fault) => return Poll::Ready(Err(fault)),
                    }
                    1
                }
                At::Tiles(..) => match ready!(self.tile(work)) {
                    Ok(()) => 0,
                    Err(fault) => return Poll::Ready(Err(fault)),
                },
                At::Done => {
                    let planes = std::mem::take(&mut self.picture.planes);
                    let color = self.sequence.color;
                    return Poll::Ready(Ok(Frame { planes, color }));
                }
                _ => self.filter(),
            };
            *work = work.saturating_sub(done);
        }
    }

    /// Reads an OBU, and says whether the frame's last tile was in it.
    fn unit(&mut self) -> Result<bool, Fault> {
        if self.rest.is_empty() {
            return Err(Fault::Cut);
        }
        let bytes = self.bytes.clone();
        let of = &bytes[self.rest.clone()];
        let Unit {
            kind,
            layer,
            content,
        } = unit(of)?;
        let first = self.rest.start + content.start;
        self.rest.start += content.end;
        let of = &of[content];
        let idc = self.sequence.operating_points.first().map_or(0, |of| of.0);
        if let (false, 1.., Some([temporal, spatial])) = (kind == SEQUENCE_HEADER, idc, layer)
            && (idc >> temporal & 1 == 0 || idc >> (spatial + 8) & 1 == 0)
        {
            return Ok(false);
        }
        let layer = layer.unwrap_or_default();
        let mut bits = Bits::new(of);
        match kind {
            SEQUENCE_HEADER => {
                let of = Sequence::read(&mut bits).ok_or(HEADERS)?;
                if self.header.is_some() || self.has_sequence && of != self.sequence {
                    return Err(HEADERS);
                }
                if of.is_layered() {
                    return Err(Fault::Unbuilt("a picture in layers"));
                }
                self.sequence = of;
                self.has_sequence = true;
            }
            FRAME_HEADER | FRAME if self.header.is_none() => {
                if !self.has_sequence {
                    return Err(HEADERS);
                }
                self.header(&mut bits, layer)?;
                if kind == FRAME {
                    bits.at = bits.byte() * 8;
                    return self.tile_group(&mut bits, of, first);
                }
            }
            TILE_GROUP => return self.tile_group(&mut bits, of, first),
            _ => (),
        }
        Ok(false)
    }

    fn header(&mut self, bits: &mut Bits, layer: [u32; 2]) -> Result<(), Fault> {
        let header = match header::read(bits, &self.sequence, layer) {
            Ok(Stated::Frame(header)) => header,
            Ok(Stated::Other) => return Err(Fault::Unbuilt("a frame that is made of others")),
            Err(()) => return Err(HEADERS),
        };
        if [header.upscaled_width, header.height] != self.size {
            return Err(Fault::Broken("a frame of another size than its picture's"));
        }
        self.header = Some(header);
        Ok(())
    }

    /// The head of tile_group_obu: where its tiles are in the bytes, of which `of` begin at `first`.
    fn tile_group(&mut self, bits: &mut Bits, of: &[u8], first: usize) -> Result<bool, Fault> {
        let tiles = &self.header.as_ref().ok_or(HEADERS)?.tiles;
        let count = tiles.count();
        let mut part = || {
            Some(match count > 1 && bits.flag()? {
                true => [
                    bits.f(tiles.number_bits)? as usize,
                    bits.f(tiles.number_bits)? as usize,
                ],
                false => [0, count - 1],
            })
        };
        let [start, last] = part().ok_or(Fault::Cut)?;
        if start != self.tiles.len() || last < start || last >= count {
            return Err(Fault::Broken("tiles that do not follow each other"));
        }
        let mut at = bits.byte();
        for number in start..=last {
            let size = match number == last {
                true => of.len().saturating_sub(at),
                false => {
                    let bytes = of.get(at..at + tiles.size_bytes).ok_or(Fault::Cut)?;
                    at += tiles.size_bytes;
                    let size = bytes
                        .iter()
                        .rev()
                        .fold(0, |size, byte| size << 8 | usize::from(*byte));
                    size + 1
                }
            };
            if size == 0 || size > of.len() - at {
                return Err(Fault::Cut);
            }
            self.tiles.push(first + at..first + at + size);
            at += size;
        }
        Ok(last + 1 == count)
    }

    /// The headers are read and the tiles are there.
    fn begins(&mut self) {
        let header = self.header.as_ref().expect("a header before its tiles");
        self.picture = Picture::new(&self.sequence, header);
        self.at = At::Tiles(0, None);
    }

    /// Goes on in the tiles.
    fn tile(&mut self, work: &mut usize) -> Poll<Result<(), Fault>> {
        let header = self.header.as_ref().expect("a header of tiles");
        let At::Tiles(number, tile) = &mut self.at else {
            unreachable!("not in a tile");
        };
        let Some(bytes) = self.tiles.get(*number) else {
            self.at = At::Deblock(0, false, 0);
            return Poll::Ready(Ok(()));
        };
        let across = header.tiles.columns.len() - 1;
        let tile = tile.get_or_insert_with(|| {
            let at = [*number % across, *number / across];
            Box::new(Tile::new(self.bytes.clone(), bytes.clone(), header, at))
        });
        let side = if self.sequence.is_large { 128 } else { 64 };
        while *work > 0 {
            let mut decoding = Decoding {
                sequence: &self.sequence,
                header,
                picture: &mut self.picture,
                tile,
            };
            // As much as its samples are, with what goes over them more than once.
            *work = work.saturating_sub(side * side * 8);
            match decoding.superblock() {
                None => return Poll::Ready(Err(Fault::Broken("a tile's blocks"))),
                Some(false) => (),
                Some(true) => {
                    self.at = At::Tiles(*number + 1, None);
                    return Poll::Ready(Ok(()));
                }
            }
        }
        Poll::Pending
    }

    /// Does a part of a filter, and says how much work it was.
    fn filter(&mut self) -> usize {
        let header = self.header.as_ref().expect("a header of a frame");
        let picture = &mut self.picture;
        let color = self.sequence.color;
        let planes = picture.planes.len();
        let most = (1 << color.depth) - 1;
        let halves = |plane: usize| if plane > 0 { color.subsampling } else { [0, 0] };
        let restores = |plane: usize| header.restoration[plane].is_some();
        let scale = |picture: &Picture, plane: usize| {
            (header.superres_denominator != 8).then(|| {
                let [x, _] = halves(plane);
                let width = header.upscaled_width.div_ceil(1 << x);
                superres::Scale::new(
                    picture.planes[plane].width,
                    width,
                    (picture.across * 4) >> x,
                )
            })
        };
        let (next, done) = match &mut self.at {
            At::Deblock(plane, is_across, row) => {
                let levels = header.loop_filter.levels;
                let is_filtered = match *plane {
                    0 => levels[..2] != [0; 2],
                    plane => levels[..2] != [0; 2] && levels[1 + plane] != 0,
                };
                let count = if is_filtered {
                    picture.down >> halves(*plane)[1]
                } else {
                    0
                };
                if *row < count {
                    let done =
                        deblock::row(picture, &self.sequence, header, *plane, *is_across, *row);
                    *row += 1;
                    return done * 64;
                }
                let next = match (*is_across, *plane + 1) {
                    (false, _) => At::Deblock(*plane, true, 0),
                    (true, next) if next < planes => At::Deblock(next, false, 0),
                    _ => At::Edges(0),
                };
                (next, 1)
            }
            At::Edges(plane) if *plane < planes => {
                let mut done = 1;
                if restores(*plane) {
                    let scale = scale(picture, *plane);
                    let of = &picture.planes[*plane];
                    self.edges[*plane] = restoration::Edges::of(of, halves(*plane)[1], scale, most);
                    done += header.upscaled_width * of.height / 8;
                }
                *plane += 1;
                return done;
            }
            At::Edges(_) => (At::Cdef(0), 1),
            At::Cdef(row) if header.cdef.is_some() && *row < picture.down => {
                let done = cdef::row(picture, &self.sequence, header, &mut self.cdef, *row);
                *row += 2;
                return done * 64 * 8;
            }
            At::Cdef(_) => match scale(picture, 0) {
                Some(scale) => (At::Upscale(0, 0, scale.plane(&picture.planes[0])), 1),
                None => (At::Restore(0, 0, 0), 1),
            },
            At::Upscale(plane, row, to) => {
                let of = scale(picture, *plane).expect("a frame that is upscaled");
                let from = &picture.planes[*plane];
                if *row < from.height {
                    let stride = to.stride;
                    of.row(from.row(*row), &mut to.samples[*row * stride..], most);
                    *row += 1;
                    return stride * 8;
                }
                picture.planes[*plane] = std::mem::take(to);
                let next = *plane + 1;
                match next < planes {
                    true => {
                        let scale = scale(picture, next).expect("a frame that is upscaled");
                        (At::Upscale(next, 0, scale.plane(&picture.planes[next])), 1)
                    }
                    false => (At::Restore(0, 0, 0), 1),
                }
            }
            At::Restore(plane, number, column) if *plane < planes => {
                let halves = halves(*plane)[1];
                let of = &picture.planes[*plane];
                let count = restoration::Stripe::count(of.height, halves);
                if !restores(*plane) || *number == count {
                    (*plane, *number, *column) = (*plane + 1, 0, 0);
                    return 1;
                }
                if *column == 0 {
                    self.stripe.read(of, &self.edges[*plane], halves, *number);
                }
                let across = picture.restored_across[*plane][0];
                let done =
                    self.stripe
                        .filter(picture, header, *plane, *column, halves, color.depth);
                *column += 1;
                if *column == across {
                    (*number, *column) = (*number + 1, 0);
                }
                return done * 8;
            }
            At::Restore(..) => {
                self.grain = header
                    .grain
                    .as_ref()
                    .map(|of| grain::Synthesis::new(of, color));
                (At::Grain(0), 1 << 16)
            }
            At::Grain(number) => match &mut self.grain {
                Some(grain) if *number < grain::Synthesis::stripes(header.height) => {
                    grain.stripe(&mut picture.planes, *number);
                    *number += 1;
                    return header.upscaled_width * 32 * 8;
                }
                _ => (At::Done, 1),
            },
            At::Headers | At::Tiles(..) | At::Done => unreachable!("not in a filter"),
        };
        self.at = next;
        done
    }
}
