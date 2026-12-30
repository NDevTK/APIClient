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
mod inter;
mod intra;
mod macroblock;
mod picture;
mod references;
mod sets;
mod slice;
mod tables;
mod transform;

use crate::frame::BAND;
use crate::{Budget, Frame, Wrong};
use bits::Bits;
use deblock::Filter;
use macroblock::{NONE, Reference, Slice};
use picture::{Desk, Picture};
use references::{Held, Orders};
use sets::{Sequence, Set};
use slice::Header;
use std::sync::{Arc, Mutex, PoisonError};

/// §7.4.1 "nal_unit_type".
const PART: u8 = 1;
const REFRESH: u8 = 5;
const SEQUENCE: u8 = 7;
const SET: u8 = 8;

pub struct Decoder {
    /// Bytes that say how long a unit of a sample is.
    wide: usize,
    sequences: Vec<Option<Arc<Sequence>>>,
    sets: Vec<Option<Arc<Set>>>,
    held: Vec<Held>,
    orders: Orders,
    budget: Budget,
    /// Those that no picture is made at now.
    desks: Desks,
    /// The number of the last frame.
    number: u32,
}

type Desks = Arc<Mutex<Vec<Desk>>>;

/// A slice that is read but for its macroblocks, which begin behind so many bits of its payload.
struct Part {
    set: Arc<Set>,
    sequence: Arc<Sequence>,
    header: Header,
    payload: Vec<u8>,
    at: usize,
    lists: [Vec<Reference>; 2],
}

/// The making of a picture, on whichever thread. It waits there for the rows of others that it takes something from, all of which are of works that began before it.
pub struct Work {
    frame: Arc<Picture>,
    /// §8.2.1 PicOrderCnt, that of the frame but where the order begins anew behind it.
    order: i32,
    parts: Vec<Part>,
    desk: Option<Desk>,
    desks: Desks,
}

impl Work {
    pub fn run(mut self) -> Result<(), Wrong> {
        let mut desk = self.desk.take().expect("it is not taken before");
        let made = self.makes(&mut desk);
        let mut desks = self.desks.lock().unwrap_or_else(PoisonError::into_inner);
        desks.push(desk);
        made
    }

    fn makes(&self, desk: &mut Desk) -> Result<(), Wrong> {
        let filter = |of: &Part| Filter {
            kind: of.header.deblocking,
            offsets: of.header.offsets,
        };
        let filters: Vec<Filter> = self.parts.iter().map(filter).collect();
        let mut count = 0;
        for (number, part) in self.parts.iter().enumerate() {
            if part.header.first as usize != count {
                return Err(Wrong::Broken);
            }
            let slice = Slice {
                sequence: &part.sequence,
                set: &part.set,
                header: &part.header,
                lists: &part.lists,
                number: number as u16,
                filters: &filters,
                order: self.order,
                desk,
                frame: &self.frame,
            };
            count += slice.decode(Bits::from(&part.payload, part.at))?;
        }
        if count < desk.all.len() {
            return Err(Wrong::Broken);
        }
        let rows = self.frame.height / 16;
        deblock::row(desk, &filters, rows - 1);
        // The others were given as the row of macroblocks behind the next was read.
        let given = rows.saturating_sub(2) / (BAND / 16);
        let is_reference = self.parts[0].header.is_reference;
        for at in given..self.frame.bands() {
            let motion = is_reference.then_some(&desk.motion);
            self.frame.gives(at, &desk.planes, motion);
        }
        Ok(())
    }
}

impl Drop for Work {
    fn drop(&mut self) {
        // Of one that is whole nothing is left to say.
        self.frame.breaks();
    }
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
            budget,
            desks: Desks::default(),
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

    /// The picture that a sample of the file is.
    pub fn decode(&mut self, sample: &[u8]) -> Result<Arc<Frame>, Wrong> {
        let (frame, work) = self.begins(sample)?;
        work.run()?;
        Ok(frame)
    }

    /// For how many more pictures of the last one's size there is room.
    pub fn fits(&self) -> usize {
        let size = self.held.last().map(|of| [of.frame.width, of.frame.height]);
        let each = size.map(|size| Picture::weight(size) + Desk::weight(size));
        each.map_or(usize::MAX, |each| self.budget.left() / each)
    }

    /// Whether a sample is a picture that no other is made from, so that nothing misses one that is left out.
    pub fn is_last(&self, sample: &[u8]) -> bool {
        let mut parts = self.units(sample).filter_map(Result::ok);
        let is_part =
            |unit: &&[u8]| matches!(unit.first().map(|of| of & 0x1F), Some(PART | REFRESH));
        parts
            .find(is_part)
            .is_some_and(|unit| unit[0] >> 5 & 3 == 0)
    }

    /// The units of a sample, each behind its length.
    fn units<'a>(
        &self,
        sample: &'a [u8],
    ) -> impl Iterator<Item = Result<&'a [u8], Wrong>> + use<'a> {
        let wide = self.wide;
        let mut rest = sample;
        std::iter::from_fn(move || {
            if rest.is_empty() {
                return None;
            }
            let long = rest
                .get(..wide)
                .map(|long| long.iter().fold(0, |all, of| all << 8 | usize::from(*of)));
            let unit = long.and_then(|long| rest.get(wide..)?.get(..long));
            rest = unit.map_or(&[], |unit| &rest[wide + unit.len()..]);
            Some(unit.ok_or(Wrong::Broken))
        })
    }

    /// Reads what a sample says of its picture, which is made as the work that comes with it runs: what the next sample needs of this one is known already. All is
    /// as before where there is no room for it (`Wrong::Full`).
    pub fn begins(&mut self, sample: &[u8]) -> Result<(Arc<Frame>, Work), Wrong> {
        let mut parts: Vec<Part> = Vec::new();
        for unit in self.units(sample) {
            let unit = unit?;
            match unit.first().map(|of| of & 0x1F) {
                Some(PART | REFRESH) => {
                    let part = self.part(unit)?;
                    // One that begins again is what stands for the same picture once more.
                    if parts.is_empty() || part.header.first > 0 {
                        parts.push(part);
                    }
                }
                Some(SEQUENCE | SET) if parts.is_empty() => self.reads(unit)?,
                Some(2..=4) => return Err(Wrong::Unknown("slices in parts")),
                _ => {}
            }
        }
        let first = parts.first().ok_or(Wrong::Broken)?;
        let (header, sequence) = (first.header.clone(), first.sequence.clone());
        let size = |of: &Sequence| [of.width, of.height].map(|of| 16 * of as usize);
        let is_same = |of: &Part| size(&of.sequence) == size(&sequence);
        if !parts.iter().all(is_same) || parts.len() >= usize::from(NONE) {
            return Err(Wrong::Broken);
        }
        let size = size(&sequence);
        let (taken, desk) = {
            let mut desks = self.desks.lock().unwrap_or_else(PoisonError::into_inner);
            let mut taken = self.budget.takes(Picture::weight(size));
            if taken.is_none() {
                // More pictures were made at once before than there is room for now.
                desks.truncate(1);
                taken = self.budget.takes(Picture::weight(size));
            }
            let taken = taken.ok_or(Wrong::Full)?;
            (taken, Desk::of(&mut desks, size, &self.budget)?)
        };
        let mut frame = Frame::new(size, Some(taken));
        if (self.held.iter()).any(|of| [of.frame.width, of.frame.height] != size) {
            self.held.clear();
        }
        self.orders.fills(&mut self.held, &header, &sequence);
        self.number = self.number.wrapping_add(1).max(1);
        (frame.crop, frame.color) = (sequence.crop, sequence.color);
        let order = self.orders.order(&header, &sequence);
        for part in &mut parts {
            part.lists = references::lists(&self.held, &part.header, order, &part.sequence)?;
        }
        let later = self.orders.marks(&mut self.held, &header, &sequence);
        let picture = Picture::new(frame, self.number, later.unwrap_or(order));
        let (frame, picture) = (picture.frame.clone(), Arc::new(picture));
        if header.is_reference {
            (self.orders).holds(&mut self.held, &header, picture.clone());
        }
        let work = Work {
            frame: picture,
            order,
            parts,
            desk: Some(desk),
            desks: self.desks.clone(),
        };
        Ok((frame, work))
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
                self.sequences[number as usize] = Some(Arc::new(of));
            }
            Some(SET) => {
                let all = &self.sequences;
                let named = |i: u32| all.get(i as usize)?.as_deref();
                let (number, of) = Set::read(&payload, named)?;
                self.sets[number as usize] = Some(Arc::new(of));
            }
            _ => {}
        }
        Ok(())
    }

    fn part(&self, unit: &[u8]) -> Result<Part, Wrong> {
        let payload = bits::payload(&unit[1..]);
        let mut bits = Bits::new(&payload);
        let [first, kind, number] = [(); 3].map(|()| bits.unsigned());
        let set = self.sets.get(number as usize).and_then(Option::as_ref);
        let set = set.ok_or(Wrong::Broken)?.clone();
        let sequence = self.sequences[set.sequence as usize].as_ref();
        let sequence = sequence.ok_or(Wrong::Broken)?.clone();
        let of_unit = (unit[0] >> 5 & 3, unit[0] & 0x1F);
        let names = [first, kind, number];
        let header = Header::read(&mut bits, of_unit, &sequence, &set, names)?;
        let at = bits.at();
        Ok(Part {
            set,
            sequence,
            header,
            payload,
            at,
            lists: Default::default(),
        })
    }
}
