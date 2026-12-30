//! AV1 (the AV1 Bitstream & Decoding Process Specification, version 1.0.0 with errata 1): the pictures of a film, and a picture by itself as AVIF has one.
//!
//! Residual. Not covered: a frame that names one which was lost, by ref_order_hint (§7.20), and OBU_TILE_LIST (§7.3.3 "Large scale tile decoding process"). The next diff
//! builds: a grey frame in the place of the lost one. Absence shows as: `Wrong::Broken` behind a gap in a stream that says it goes on without what was lost.

mod bits;
mod blocks;
mod cdef;
mod cdfs;
mod deblock;
mod defaults;
mod filters;
mod frames;
mod gaussian;
mod grain;
mod header;
mod inter;
mod inter_modes;
mod intra;
mod masks;
mod mixes;
mod modes;
mod motion_field;
mod palette;
mod quantizers;
mod rebuild;
mod residual;
mod restoration;
mod scan;
mod sequence;
mod size;
mod superres;
mod symbols;
mod tile;
mod transform;
mod vectors;
mod warp;

use std::ops::Range;
use std::sync::Arc;

use crate::{Budget, Frame, Wrong};
use bits::Bits;
pub use frames::Work;
use frames::{Desks, Held, Making};
use header::{Header, KEPT, Stated};
use rebuild::Reference;
pub use sequence::Color;
use sequence::Sequence;

/// The kinds of OBU, by the numbers of §6.2.2 "OBU header semantics".
const SEQUENCE_HEADER: u32 = 1;
const FRAME_HEADER: u32 = 3;
const TILE_GROUP: u32 = 4;
const FRAME: u32 = 6;

/// The kind of the OBU at a place and where its content is.
struct Unit {
    kind: u32,
    /// The temporal and the spatial layer, where it says them.
    layer: Option<[u32; 2]>,
    content: Range<usize>,
}

/// open_bitstream_unit's own header.
fn unit(of: &[u8]) -> Result<Unit, Wrong> {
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
    let (is_forbidden, kind, layer, content) = head().ok_or(Wrong::Cut)?;
    match (is_forbidden, content.end <= of.len()) {
        (true, _) => Err(Wrong::Broken),
        (_, false) => Err(Wrong::Cut),
        _ => Ok(Unit {
            kind,
            layer,
            content,
        }),
    }
}

/// What a stream's headers state.
pub struct Head {
    pub color: Color,
    /// Whether a frame has layers of several sizes.
    pub is_layered: bool,
    /// The first frame's size. None is one that is no picture by itself.
    pub size: Option<[usize; 2]>,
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
                let layer = layer.unwrap_or_default();
                let stated = header::read(&mut bits, sequence, layer, &Default::default());
                let size = match stated? {
                    Stated::Frame(of) if of.is_shown => Some([of.upscaled_width, of.height]),
                    _ => None,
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

/// What is known of the frames before as the next begins.
#[derive(Clone, Default)]
struct Now {
    sequence: Option<Arc<Sequence>>,
    held: [Option<Held>; KEPT],
    /// What a sample shows that says nothing of it.
    shown: Option<Arc<Frame>>,
}

pub struct Decoder {
    now: Now,
    budget: Budget,
    /// The one size that its pictures may have.
    size: Option<[usize; 2]>,
    desks: Arc<Desks>,
}

/// A frame whose header is read and whose tiles come.
struct Coming {
    header: Header,
    tiles: Vec<Range<usize>>,
}

impl Decoder {
    /// `budget`: what its frames may have.
    pub fn new(budget: Budget) -> Decoder {
        Decoder {
            now: Now::default(),
            budget,
            size: None,
            desks: Arc::default(),
        }
    }

    /// One of a picture that is of this size: nothing is made of any other.
    pub fn of_size(budget: Budget, size: [usize; 2]) -> Decoder {
        Decoder {
            size: Some(size),
            ..Decoder::new(budget)
        }
    }

    /// The picture that a sample of the file is.
    pub fn decode(&mut self, sample: &[u8]) -> Result<Arc<Frame>, Wrong> {
        let (frame, works) = self.begins(sample)?;
        works.into_iter().try_for_each(Work::run)?;
        Ok(frame)
    }

    /// How samples stand for colours, once anything has said so.
    pub fn color(&self) -> Option<Color> {
        self.now.sequence.as_ref().map(|of| of.color)
    }

    /// For how many more pictures of the largest size there is room.
    pub fn fits(&self) -> usize {
        let Some(of) = &self.now.sequence else {
            return usize::MAX;
        };
        let size = whole(of.max_size.map(|side| side as usize));
        self.budget.left() / (frame_weight(&of.color, size) + Desks::weight(&of.color, size))
    }

    /// Whether nothing misses a sample that is left out: it has no more than frames that are shown and that none is made from.
    pub fn is_last(&self, sample: &[u8]) -> bool {
        self.is_unmissed(sample).unwrap_or(false)
    }

    /// None of one that is damaged.
    fn is_unmissed(&self, mut of: &[u8]) -> Option<bool> {
        let sequence = self.now.sequence.as_ref()?;
        let known = |of: &Option<Held>| of.as_ref().map(|of| of.known.clone());
        let kept = self.now.held.each_ref().map(known);
        while !of.is_empty() {
            let Unit {
                kind,
                layer,
                content,
            } = unit(of).ok()?;
            let mut bits = Bits::new(&of[content.clone()]);
            of = &of[content.end..];
            match kind {
                SEQUENCE_HEADER => return Some(false),
                FRAME_HEADER | FRAME => {
                    let layer = layer.unwrap_or_default();
                    match header::read(&mut bits, sequence, layer, &kept)? {
                        Stated::Frame(of) if of.refreshes == 0 => (),
                        Stated::Shown(which) if !kept[which].as_ref()?.is_key => (),
                        _ => return Some(false),
                    }
                }
                _ => (),
            }
        }
        Some(true)
    }

    /// The picture that is shown from a sample on, which is the last one where the sample shows none, and the works that make its frames, which run in this order: what
    /// the next sample needs of them is known already. All is as before where there is no room for them (`Wrong::Full`).
    pub fn begins(&mut self, sample: &[u8]) -> Result<(Arc<Frame>, Vec<Work>), Wrong> {
        let mut now = self.now.clone();
        let mut works = Vec::new();
        let bytes: Arc<[u8]> = sample.into();
        let mut coming: Option<Coming> = None;
        let mut first = 0;
        while first < sample.len() {
            let own = &sample[first..];
            let Unit {
                kind,
                layer,
                content,
            } = unit(own)?;
            let (begin, of) = (first + content.start, &own[content.clone()]);
            first += content.end;
            let mut bits = Bits::new(of);
            if kind == SEQUENCE_HEADER {
                let of = Sequence::read(&mut bits).ok_or(Wrong::Broken)?;
                if now.sequence.as_deref() != Some(&of) {
                    now.sequence = Some(Arc::new(of));
                }
                continue;
            }
            let Some(sequence) = now.sequence.clone() else {
                continue;
            };
            let idc = sequence.operating_points.first().map_or(0, |of| of.0);
            if let (1.., Some([temporal, spatial])) = (idc, layer)
                && (idc >> temporal & 1 == 0 || idc >> (spatial + 8) & 1 == 0)
            {
                continue;
            }
            if matches!(kind, FRAME_HEADER | FRAME) && coming.is_none() {
                let known = |of: &Option<Held>| of.as_ref().map(|of| of.known.clone());
                let kept = now.held.each_ref().map(known);
                let layer = layer.unwrap_or_default();
                match header::read(&mut bits, &sequence, layer, &kept).ok_or(Wrong::Broken)? {
                    Stated::Shown(which) => {
                        let held = now.held[which].clone().ok_or(Wrong::Broken)?;
                        self.shows(&mut now, &held, &sequence, &mut works)?;
                        if held.known.is_key {
                            // §7.21 "Reference frame loading process".
                            now.held = std::array::from_fn(|_| Some(held.clone()));
                        }
                        continue;
                    }
                    Stated::Frame(header) => {
                        let size = [header.upscaled_width, header.height];
                        if self.size.is_some_and(|own| own != size) {
                            return Err(Wrong::Broken);
                        }
                        coming = Some(Coming {
                            header: *header,
                            tiles: Vec::new(),
                        });
                    }
                }
                bits.at = bits.byte() * 8;
            }
            if !matches!(kind, FRAME | TILE_GROUP) {
                continue;
            }
            let own = coming.as_mut().ok_or(Wrong::Broken)?;
            if !tile_group(&mut bits, of, begin, own)? {
                continue;
            }
            let own = coming.take().expect("just seen");
            let is_shown = own.header.is_shown;
            let (work, held) = self.work(&mut now, &sequence, own, bytes.clone())?;
            works.push(Work::frame(work));
            if is_shown {
                self.shows(&mut now, &held, &sequence, &mut works)?;
                // Of a picture by itself no more is wanted.
                if self.size.is_some() {
                    break;
                }
            }
        }
        if coming.is_some() {
            return Err(Wrong::Cut);
        }
        let shown = now.shown.clone().ok_or(Wrong::Broken)?;
        self.now = now;
        Ok((shown, works))
    }

    /// Has a frame shown, with its grain.
    fn shows(
        &self,
        now: &mut Now,
        held: &Held,
        of: &Sequence,
        works: &mut Vec<Work>,
    ) -> Result<(), Wrong> {
        let Some(grain) = &held.known.grain else {
            now.shown = Some(held.frame.clone());
            return Ok(());
        };
        let from = &held.frame;
        let size = [from.width, from.height];
        let taken = self.budget.takes(frame_weight(&of.color, size));
        let taken = taken.ok_or(Wrong::Full)?;
        let mut to = Frame::like(size, from.depth, from.halves, Some(taken));
        (to.crop, to.color) = (from.crop, from.color);
        let to = Arc::new(to);
        now.shown = Some(to.clone());
        works.push(Work::grain(held, to, grain.clone(), of.color));
        Ok(())
    }

    fn work(
        &self,
        now: &mut Now,
        of: &Arc<Sequence>,
        coming: Coming,
        bytes: Arc<[u8]>,
    ) -> Result<(Making, Held), Wrong> {
        let Coming { header, tiles } = coming;
        let units = header.units();
        let size = whole([header.width, header.height]);
        // A frame that is upscaled has rows of its own.
        let across = match header.superres_denominator {
            8 => size[0],
            _ => header.upscaled_width.next_multiple_of(8),
        };
        let sides = [across, units[1] * 4];
        let color = &of.color;
        let takes = || {
            let taken = self.budget.takes(frame_weight(color, sides));
            let desk = self.desks.takes(color, size, &self.budget)?;
            Ok((desk, taken.ok_or(Wrong::Full)?))
        };
        let (desk, taken) = match takes() {
            Err(Wrong::Full) => {
                // More pictures were made at once before than there is room for now.
                self.desks.lets_go();
                takes()?
            }
            taken => taken?,
        };
        let mut frame = Frame::like(sides, color.depth, color.subsampling, Some(taken));
        let beyond = [sides[0] - header.upscaled_width, sides[1] - header.height];
        frame.crop = [0, beyond[0] as u32, 0, beyond[1] as u32];
        frame.color = crate::Color {
            is_full: color.is_full_range,
            primaries: color.cicp[0],
            transfer: color.cicp[1],
            matrix: color.cicp[2],
        };
        let mut kept: Box<[Option<Held>; KEPT]> = Box::default();
        let mut references = [const { None }; KEPT];
        if !header.known.is_intra {
            for (i, which) in header.references.iter().enumerate() {
                let held = now.held[*which].clone().ok_or(Wrong::Broken)?;
                let own = [header.width, header.height];
                references[i + 1] = Reference::new(held.frame.clone(), &held.known, own);
                kept[i + 1] = Some(held);
            }
        }
        let before = header.before.and_then(|which| now.held[which].clone());
        let held = Held::new(header.known.clone(), Arc::new(frame));
        for (i, to) in now.held.iter_mut().enumerate() {
            if header.refreshes >> i & 1 != 0 {
                *to = Some(held.clone());
            }
        }
        let making = Making::new(
            of.clone(),
            header,
            (bytes, tiles),
            (kept, references, before),
            &held,
            desk,
            &self.desks,
        );
        Ok((making, held))
    }

    /// The next sample is one that needs no other, from another place of the film.
    pub fn resets(&mut self) {
        self.now = Now {
            sequence: self.now.sequence.take(),
            ..Now::default()
        };
    }
}

/// That of the superblocks of 128 samples that a picture of this size lies in.
fn whole(size: [usize; 2]) -> [usize; 2] {
    size.map(|of| of.next_multiple_of(128))
}

/// What a frame has of the budget: each plane of chroma that is not halved both ways counts as one of luma.
fn frame_weight(of: &Color, size: [usize; 2]) -> usize {
    let bytes = if of.depth == 8 { 1 } else { 2 };
    match of.subsampling {
        [1, 1] => Frame::weight(size) * bytes,
        _ => size[0] * size[1] * 3 * bytes,
    }
}

/// The head of tile_group_obu: where its tiles are in the sample, of which `of` begin at `first`. Whether the frame's last tile was in it.
fn tile_group(
    bits: &mut Bits,
    of: &[u8],
    first: usize,
    coming: &mut Coming,
) -> Result<bool, Wrong> {
    let tiles = &coming.header.tiles;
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
    let [start, last] = part().ok_or(Wrong::Cut)?;
    if start != coming.tiles.len() || last < start || last >= count {
        return Err(Wrong::Broken);
    }
    let mut at = bits.byte();
    for number in start..=last {
        let size = match number == last {
            true => of.len().saturating_sub(at),
            false => {
                let bytes = of.get(at..at + tiles.size_bytes).ok_or(Wrong::Cut)?;
                at += tiles.size_bytes;
                let bytes = bytes.iter().rev();
                bytes.fold(0, |size, byte| size << 8 | usize::from(*byte)) + 1
            }
        };
        if size == 0 || size > of.len() - at {
            return Err(Wrong::Cut);
        }
        coming.tiles.push(first + at..first + at + size);
        at += size;
    }
    Ok(last + 1 == count)
}
