//! ITU-T H.264 Advanced video coding: pictures of whole frames with 4:2:0 samples of 8 bits, of the profiles Baseline, Main and High. The sections
//! are those of the edition of August 2024.
//!
//! Residual. Not covered: pictures of two fields, slices in any order or in groups, those that switch between streams, and more than 8 bits or
//! other samples than 4:2:0. The next diff builds: the pictures of fields, once a film asks for them. Absence shows as: `Wrong::Unknown`.

mod bits;
mod cabac;
mod cabac_block;
mod cavlc;
mod deblock;
mod frame;
mod inter;
mod intra;
mod macroblock;
mod references;
mod sets;
mod slice;
mod tables;
mod transform;

pub use frame::Frame;

use crate::{Budget, Wrong};
use bits::Bits;
use deblock::Filter;
use macroblock::{Macroblock, NONE, Slice};
use references::{Held, Orders};
use sets::{Sequence, Set};
use slice::Header;
use std::sync::Arc;

/// §7.4.1 "nal_unit_type".
const PART: u8 = 1;
const REFRESH: u8 = 5;
const SEQUENCE: u8 = 7;
const SET: u8 = 8;

pub struct Decoder {
    /// Bytes that say how long a unit of a sample is.
    wide: usize,
    sequences: Vec<Option<Sequence>>,
    sets: Vec<Option<Set>>,
    held: Vec<Held>,
    orders: Orders,
    /// Frames that were given out, whose room is used again once nobody has them.
    room: Vec<Arc<Frame>>,
    budget: Budget,
    macroblocks: Vec<Macroblock>,
    differences: [Vec<[u8; 2]>; 2],
    /// The number of the last frame.
    number: u32,
}

/// A picture whose slices are read one after the other.
struct Picture {
    frame: Frame,
    header: Header,
    filters: Vec<Filter>,
    /// How many macroblocks it has so far.
    count: usize,
}

impl Decoder {
    /// ISO/IEC 14496-15 §5.3.3.1 AVCDecoderConfigurationRecord, of what an MP4 file says of its track.
    /// `budget`: what its frames may have.
    pub fn new(record: &[u8], budget: Budget) -> Result<Decoder, Wrong> {
        let mut new = Decoder {
            wide: usize::from(record.get(4).ok_or(Wrong::Broken)? & 3) + 1,
            sequences: vec![None; 32],
            sets: vec![None; 256],
            held: Vec::new(),
            orders: Orders::default(),
            room: Vec::new(),
            budget,
            macroblocks: Vec::new(),
            differences: [Vec::new(), Vec::new()],
            number: 0,
        };
        let mut rest = record.get(5..).ok_or(Wrong::Broken)?;
        for mask in [0x1F, 0xFF] {
            let (count, more) = rest.split_first().ok_or(Wrong::Broken)?;
            rest = more;
            for _ in 0..count & mask {
                let long = rest.first_chunk().ok_or(Wrong::Broken)?;
                let long = usize::from(u16::from_be_bytes(*long));
                let unit = rest.get(2..2 + long).ok_or(Wrong::Broken)?;
                new.reads(unit)?;
                rest = &rest[2 + long..];
            }
        }
        Ok(new)
    }

    /// The picture that a sample of the file is. An error leaves what came before as it is, and the next picture that needs no other is right again.
    pub fn decode(&mut self, sample: &[u8]) -> Result<Arc<Frame>, Wrong> {
        let mut rest = sample;
        let mut picture = None;
        while !rest.is_empty() {
            let long = rest.get(..self.wide).ok_or(Wrong::Broken)?;
            let long = long.iter().fold(0, |all, of| all << 8 | usize::from(*of));
            let unit = rest.get(self.wide..).and_then(|rest| rest.get(..long));
            let unit = unit.ok_or(Wrong::Broken)?;
            rest = &rest[self.wide + long..];
            match unit.first().map(|of| of & 0x1F) {
                Some(PART | REFRESH) => self.slice(unit, &mut picture)?,
                Some(SEQUENCE | SET) if picture.is_none() => self.reads(unit)?,
                Some(2..=4) => return Err(Wrong::Unknown("slices in parts")),
                _ => {}
            }
        }
        self.ends(picture.ok_or(Wrong::Broken)?)
    }

    /// The next sample is one that needs no other, from another place of the film.
    pub fn resets(&mut self) {
        self.held.clear();
        self.orders = Orders::default();
    }

    /// A parameter set.
    fn reads(&mut self, unit: &[u8]) -> Result<(), Wrong> {
        let payload = bits::payload(unit.get(1..).unwrap_or(&[]));
        match unit.first().map(|of| of & 0x1F) {
            Some(SEQUENCE) => {
                let (number, of) = Sequence::read(&payload)?;
                self.sequences[number as usize] = Some(of);
            }
            Some(SET) => {
                let all = &self.sequences;
                let named = |i: u32| all.get(i as usize).and_then(Option::as_ref);
                let (number, of) = Set::read(&payload, named)?;
                self.sets[number as usize] = Some(of);
            }
            _ => {}
        }
        Ok(())
    }

    fn slice(&mut self, unit: &[u8], picture: &mut Option<Picture>) -> Result<(), Wrong> {
        let payload = bits::payload(&unit[1..]);
        let mut bits = Bits::new(&payload);
        let [first, kind, number] = [(); 3].map(|()| bits.unsigned());
        let set = self.sets.get(number as usize).and_then(Option::as_ref);
        let set = set.ok_or(Wrong::Broken)?;
        let sequence = self.sequences[set.sequence as usize].as_ref();
        let sequence = sequence.ok_or(Wrong::Broken)?;
        let of_unit = (unit[0] >> 5 & 3, unit[0] & 0x1F);
        let names = [first, kind, number];
        let header = Header::read(&mut bits, of_unit, sequence, set, names)?;
        let picture = match picture {
            Some(picture) if first > 0 => picture,
            // The rest of what stands for the same picture again.
            Some(_) => return Ok(()),
            None => {
                let new = Self::begins(
                    &mut self.held,
                    &mut self.orders,
                    (&mut self.room, &self.budget),
                    &mut self.number,
                    (sequence, &header),
                )?;
                let count = (sequence.width * sequence.height) as usize;
                self.macroblocks.clear();
                self.macroblocks.resize(count, Macroblock::NEW);
                for of in &mut self.differences {
                    of.resize(16 * count, [0; 2]);
                }
                picture.insert(new)
            }
        };
        let size = [sequence.width, sequence.height].map(|of| 16 * of as usize);
        let is_same = [picture.frame.width, picture.frame.height] == size;
        if !is_same || picture.filters.len() >= usize::from(NONE) {
            return Err(Wrong::Broken);
        }
        let lists = references::lists(&self.held, &header, picture.frame.order, sequence)?;
        let slice = Slice {
            sequence,
            set,
            header: &header,
            lists: &lists,
            number: picture.filters.len() as u16,
            frame: &mut picture.frame,
            all: &mut self.macroblocks,
            differences: &mut self.differences,
        };
        picture.filters.push(Filter {
            kind: header.deblocking,
            offsets: header.offsets,
        });
        picture.count += slice.decode(bits)?;
        Ok(())
    }

    /// The first slice of a picture: its place among the others, and room for it.
    fn begins(
        held: &mut Vec<Held>,
        orders: &mut Orders,
        (room, budget): (&mut Vec<Arc<Frame>>, &Budget),
        number: &mut u32,
        (sequence, header): (&Sequence, &Header),
    ) -> Result<Picture, Wrong> {
        let size = [sequence.width, sequence.height].map(|of| 16 * of as usize);
        if held
            .iter()
            .any(|of| [of.frame.width, of.frame.height] != size)
        {
            held.clear();
        }
        orders.fills(held, header, sequence);
        room.retain(|of| [of.width, of.height] == size);
        let free = room.iter().position(|of| Arc::strong_count(of) == 1);
        let old = free.and_then(|free| Arc::into_inner(room.swap_remove(free)));
        let mut frame = Frame::new(old, size, budget)?;
        *number = number.wrapping_add(1).max(1);
        frame.number = *number;
        frame.order = orders.order(header, sequence);
        (frame.crop, frame.color) = (sequence.crop, sequence.color);
        Ok(Picture {
            frame,
            header: header.clone(),
            filters: Vec::new(),
            count: 0,
        })
    }

    /// All slices of the picture were read.
    fn ends(&mut self, picture: Picture) -> Result<Arc<Frame>, Wrong> {
        let Picture {
            mut frame,
            header,
            filters,
            count,
        } = picture;
        if count < self.macroblocks.len() {
            return Err(Wrong::Broken);
        }
        deblock::all(&mut frame, &self.macroblocks, &filters);
        let set = self.sets[header.set as usize].as_ref();
        let sequence = set.and_then(|set| self.sequences[set.sequence as usize].as_ref());
        let sequence = sequence.ok_or(Wrong::Broken)?;
        let order = self.orders.marks(&mut self.held, &header, sequence);
        frame.order = order.unwrap_or(frame.order);
        let frame = Arc::new(frame);
        if header.is_reference {
            self.orders.holds(&mut self.held, &header, frame.clone());
        }
        self.room.push(frame.clone());
        Ok(frame)
    }
}
