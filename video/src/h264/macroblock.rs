//! §7.3.4 Slice data syntax and §7.3.5 Macroblock layer syntax, and §8.3 to §8.5 behind each macroblock.

use super::bits::Bits;
use super::cabac::Arithmetic;
use super::cabac_block::{AC, CHROMA_AC, CHROMA_DC, CODED, DC, EIGHT, FOUR};
use super::cavlc::{self, Near};
use super::deblock::{self, Filter};
use super::inter::{self, Block, Weight};
use super::intra::{self, Beside, Place};
use super::picture::{Desk, NOBODY, Picture};
use super::sets::{Sequence, Set};
use super::slice::{Header, Kind};
use super::tables::{
    CBP_INTER, CBP_INTER_GREY, CBP_INTRA, CBP_INTRA_GREY, CHROMA_QP, ZIGZAG, ZIGZAG_8X8,
};
use super::transform;
use crate::Wrong;
use crate::frame::BAND;
use std::sync::Arc;

/// How a macroblock was predicted.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum What {
    /// Intra_4x4.
    #[default]
    Four,
    /// Intra_8x8.
    Eight,
    /// Intra_16x16.
    Sixteen,
    /// I_PCM.
    Raw,
    Inter,
}

/// No slice has this number.
pub const NONE: u16 = u16::MAX;

/// What a macroblock is to those beside it and to the filter behind all.
#[derive(Clone, Copy, Debug)]
pub struct Macroblock {
    /// The number of its slice in the picture.
    pub slice: u16,
    pub what: What,
    pub is_skipped: bool,
    /// B_Skip or B_Direct_16x16.
    is_direct: bool,
    /// `transform_size_8x8_flag`.
    pub has_eight: bool,
    /// Its quantizers for luma and both of chroma.
    pub quantizers: [u8; 3],
    /// `CodedBlockPatternLuma` and `CodedBlockPatternChroma`.
    luma: u8,
    chroma: u8,
    /// The `coded_block_flag` of the DC of luma and both of chroma.
    dcs: [bool; 3],
    chroma_mode: u8,
    /// All of it is predicted by one motion.
    pub is_plain: bool,
    /// Which of its blocks of 8x8 have the motion that B_Direct has.
    direct: u8,
    /// Which blocks of 4x4 have a coefficient, or lie in one of 8x8 that has.
    pub coded: u16,
    /// How many coefficients each block of 4x4 has, row by row, and those of chroma behind them: or 1 for a `coded_block_flag`.
    counts: [u8; 24],
    /// The Intra_4x4 or Intra_8x8 mode of each block of 4x4.
    modes: [u8; 16],
}

impl Macroblock {
    pub const NEW: Macroblock = Macroblock {
        slice: NONE,
        what: What::Four,
        is_skipped: false,
        is_direct: false,
        has_eight: false,
        quantizers: [0; 3],
        luma: 0,
        chroma: 0,
        dcs: [false; 3],
        chroma_mode: 0,
        is_plain: false,
        direct: 0,
        coded: 0,
        counts: [0; 24],
        modes: [MEAN; 16],
    };

    pub fn is_intra(&self) -> bool {
        self.what != What::Inter
    }
}

/// "Intra_4x4_DC".
const MEAN: u8 = 2;

/// A picture that a slice takes samples from.
#[derive(Clone)]
pub struct Reference {
    pub frame: Arc<Picture>,
    pub is_long: bool,
}

enum Reader<'a> {
    Lengths(Bits<'a>),
    Arithmetic(Box<Arithmetic<'a>>),
}

/// Where the blocks of 4x4 lie, in the order in which they are read: Figure 6-10.
const ORDER: [[usize; 2]; 16] = {
    let mut all = [[0; 2]; 16];
    let mut i = 0;
    while i < 16 {
        all[i] = [(i & 1) + (i >> 2 & 1) * 2, (i >> 1 & 1) + (i >> 3) * 2];
        i += 1;
    }
    all
};

/// Whether the block of 4x4 at the first place is read before that at the other.
fn is_before(one: [usize; 2], other: [usize; 2]) -> bool {
    let at = |[x, y]: [usize; 2]| (x & 1) + (y & 1) * 2 + (x >> 1) * 4 + (y >> 1) * 8;
    at(one) < at(other)
}

/// The macroblocks beside one, by their places, where they are in its slice.
#[derive(Clone, Copy, Default)]
struct Near4 {
    left: Option<usize>,
    above: Option<usize>,
    right: Option<usize>,
    corner: Option<usize>,
}

/// The coefficients of a macroblock, made large again.
struct Levels {
    four: [[i32; 16]; 16],
    eight: [[i32; 64]; 4],
    chroma: [[i32; 16]; 8],
    /// Which blocks of each have some, and which none but the first.
    has: [u16; 3],
    flat: [u16; 3],
}

/// §8.4.1.2.3: what the motion of a direct block of a slice needs for each reference of the first list.
struct Between {
    /// DistScaleFactor, or none for one that is kept for long.
    factors: Vec<Option<i32>>,
}

/// A slice as it is decoded.
pub struct Slice<'a> {
    pub sequence: &'a Sequence,
    pub set: &'a Set,
    pub header: &'a Header,
    pub lists: &'a [Vec<Reference>; 2],
    /// Its own among the slices of the picture, and what each of these says of the filter behind all.
    pub number: u16,
    pub filters: &'a [Filter],
    /// §8.2.1 PicOrderCnt of the picture.
    pub order: i32,
    /// Where the picture is made, and what others see of that.
    pub desk: &'a mut Desk,
    pub frame: &'a Picture,
}

struct Worker<'a, 'b> {
    of: Slice<'a>,
    reader: Reader<'b>,
    width: usize,
    /// The place of the macroblock.
    at: usize,
    x: usize,
    y: usize,
    near: Near4,
    quantizer: i32,
    /// `mb_qp_delta` of the last macroblock was not 0.
    has_delta: bool,
    levels: Box<Levels>,
    between: Between,
    /// §8.4.2.3 "implicit", the weight of the second for each pair of references.
    implicit: Vec<[i32; 32]>,
    /// A picture that it takes something from is broken there.
    is_lost: bool,
}

type Vector = [i16; 2];

/// Not there, and there without this list.
const AWAY: i8 = -2;
const UNUSED: i8 = -1;

impl<'a> Slice<'a> {
    /// §7.3.4: how many macroblocks it has, the first of which has the place that its header says.
    pub fn decode(self, bits: Bits<'_>) -> Result<usize, Wrong> {
        let quantizer = self.header.quantizer;
        let reader = match self.set.is_arithmetic {
            true => {
                let bytes = bits.rest();
                let kind = self.header.contexts;
                Reader::Arithmetic(Box::new(Arithmetic::new(bytes, kind, quantizer)))
            }
            false => Reader::Lengths(bits),
        };
        let (between, implicit) = self.between();
        let mut worker = Worker {
            width: self.sequence.width as usize,
            at: self.header.first as usize,
            x: 0,
            y: 0,
            near: Near4::default(),
            quantizer,
            has_delta: false,
            levels: Box::new(Levels {
                four: [[0; 16]; 16],
                eight: [[0; 64]; 4],
                chroma: [[0; 16]; 8],
                has: [0; 3],
                flat: [0; 3],
            }),
            between,
            implicit,
            is_lost: false,
            reader,
            of: self,
        };
        worker.all()
    }

    /// §8.4.1.2.3 DistScaleFactor, and §8.4.2.3.1 for the implicit weights.
    fn between(&self) -> (Between, Vec<[i32; 32]>) {
        let order = self.order;
        let factor = |one: &Reference, other: &Reference| {
            let (a, b) = (one.frame.order, other.frame.order);
            let tb = order.saturating_sub(a).clamp(-128, 127);
            let td = b.saturating_sub(a).clamp(-128, 127);
            if td == 0 || one.is_long {
                return None;
            }
            let tx = (16384 + (td / 2).abs()) / td;
            Some(((tb * tx + 32) >> 6).clamp(-1024, 1023))
        };
        let mut factors = Vec::new();
        let mut implicit = Vec::new();
        if self.header.kind == Kind::B {
            let [one, other] = self.lists;
            factors = one.iter().map(|of| factor(of, &other[0])).collect();
            if self.set.weighs_two == 2 {
                implicit = one
                    .iter()
                    .map(|one| {
                        let mut all = [32; 32];
                        for (to, other) in all.iter_mut().zip(other) {
                            let of = factor(one, other).filter(|_| !other.is_long);
                            let of = of.map(|of| of >> 2);
                            *to = of.filter(|of| (-64..=128).contains(of)).unwrap_or(32);
                        }
                        all
                    })
                    .collect();
            }
        }
        (Between { factors }, implicit)
    }
}

impl<'b> Worker<'_, 'b> {
    /// The row of macroblocks that was read last is whole. The one above it is no more predicted from then, so that the filter goes over it, and what that leaves behind it
    /// is given to others.
    fn row_ends(&mut self) {
        const ROWS: usize = BAND / 16;
        let Some(above) = self.y.checked_sub(1) else {
            return;
        };
        deblock::row(self.of.desk, self.of.filters, above);
        if above % ROWS == 0 && above > 0 {
            let motion = self.of.header.is_reference.then_some(&self.of.desk.motion);
            let at = above / ROWS - 1;
            self.of.frame.gives(at, &self.of.desk.planes, motion);
        }
    }

    fn all(&mut self) -> Result<usize, Wrong> {
        let count = self.of.desk.all.len();
        let first = self.at;
        let is_intra = self.of.header.kind == Kind::I;
        let mut skips: Option<u32> = None;
        loop {
            if self.at >= count {
                return Err(Wrong::Broken);
            }
            self.begins();
            let is_skipped = match &mut self.reader {
                _ if is_intra => false,
                Reader::Lengths(bits) => {
                    let left = match skips {
                        Some(left) => left,
                        None => bits.unsigned(),
                    };
                    skips = left.checked_sub(1);
                    left > 0
                }
                Reader::Arithmetic(_) => self.is_skipped(),
            };
            if is_skipped {
                self.skips()?;
            } else {
                self.reads()?;
            }
            if self.is_lost {
                return Err(Wrong::Broken);
            }
            self.at += 1;
            if self.at.is_multiple_of(self.width) {
                self.row_ends();
            }
            let ends = match &mut self.reader {
                Reader::Lengths(bits) => match skips {
                    // What was skipped last may be the end of the slice.
                    Some(0) => !bits.has_more(),
                    Some(_) => false,
                    None => !bits.has_more(),
                },
                Reader::Arithmetic(of) => of.ends(),
            };
            if ends {
                return Ok(self.at - first);
            }
            let is_over = match &self.reader {
                Reader::Lengths(bits) => bits.is_over(),
                Reader::Arithmetic(of) => of.is_over(),
            };
            if is_over {
                return Err(Wrong::Broken);
            }
        }
    }

    /// §6.4.9 Derivation process for neighbouring macroblock addresses and their availability.
    fn begins(&mut self) {
        let (at, width) = (self.at, self.width);
        (self.x, self.y) = (at % width, at / width);
        let own = |place: Option<usize>, is_in: bool| {
            place.filter(|place| is_in && self.of.desk.all[*place].slice == self.of.number)
        };
        self.near = Near4 {
            left: own(at.checked_sub(1), self.x > 0),
            above: own(at.checked_sub(width), true),
            right: own(at.checked_sub(width - 1), self.x + 1 < width),
            corner: own(at.checked_sub(width + 1), self.x > 0),
        };
        let quantizers = self.quantizers();
        self.of.desk.all[at] = Macroblock {
            slice: self.of.number,
            quantizers,
            ..Macroblock::NEW
        };
    }

    fn quantizers(&self) -> [u8; 3] {
        let [cb, cr] = self.of.set.color.map(|more| {
            let of = (self.quantizer + more).clamp(0, 51);
            CHROMA_QP[of as usize]
        });
        [self.quantizer as u8, cb, cr]
    }

    fn own(&mut self) -> &mut Macroblock {
        &mut self.of.desk.all[self.at]
    }

    fn beside(&self, place: Option<usize>) -> Option<&Macroblock> {
        place.map(|place| &self.of.desk.all[place])
    }

    /// How many of the left and the upper neighbour are so.
    fn near(&self, is: impl Fn(&Macroblock) -> bool) -> [usize; 2] {
        [self.near.left, self.near.above]
            .map(|place| usize::from(self.beside(place).is_some_and(&is)))
    }

    /// The decoder of a slice that is known to be read by it.
    fn arithmetic(&mut self) -> &mut Arithmetic<'b> {
        match &mut self.reader {
            Reader::Arithmetic(of) => of,
            Reader::Lengths(_) => unreachable!("a slice is read in one of the two ways"),
        }
    }

    fn is_skipped(&mut self) -> bool {
        let [a, b] = self.near(|of| !of.is_skipped);
        let base = if self.of.header.kind == Kind::P {
            11
        } else {
            24
        };
        self.arithmetic().bit(base + a + b)
    }

    // The motion.

    /// The places of a block of 4x4 of this macroblock in a picture's rows of them, and of the block of 8x8 that it is in.
    fn fours(&self, [x, y]: [usize; 2]) -> usize {
        (4 * self.y + y) * 4 * self.width + 4 * self.x + x
    }

    fn eights(&self, [x, y]: [usize; 2]) -> usize {
        (2 * self.y + y) * 2 * self.width + 2 * self.x + x
    }

    fn sets_reference(&mut self, list: usize, [x, y]: [usize; 2], [w, h]: [usize; 2], index: i8) {
        let picture = match usize::try_from(index) {
            Ok(index) => self.of.lists[list][index].frame.number,
            Err(_) => NOBODY,
        };
        let motion = (self.eights([x, y]), 2 * self.width);
        let of = &mut self.of.desk.motion;
        for row in 0..h {
            let from = motion.0 + row * motion.1;
            of.indices[list][from..from + w].fill(index);
            of.pictures[list][from..from + w].fill(picture);
        }
    }

    fn sets_vector(&mut self, list: usize, at: [usize; 2], [w, h]: [usize; 2], vector: Vector) {
        let (from, stride) = (self.fours(at), 4 * self.width);
        let all = &mut self.of.desk.motion.vectors[list];
        for row in 0..h {
            all[from + row * stride..][..w].fill(vector);
        }
    }

    fn sets_difference(&mut self, list: usize, at: [usize; 2], [w, h]: [usize; 2], of: [u8; 2]) {
        let (from, stride) = (self.fours(at), 4 * self.width);
        let all = &mut self.of.desk.differences[list];
        for row in 0..h {
            all[from + row * stride..][..w].fill(of);
        }
    }

    /// The motion of a macroblock of samples of its own.
    fn has_no_motion(&mut self) {
        for list in 0..2 {
            self.sets_reference(list, [0, 0], [2, 2], UNUSED);
            self.sets_vector(list, [0, 0], [4, 4], [0; 2]);
        }
        self.has_no_difference();
    }

    fn has_no_difference(&mut self) {
        if self.of.set.is_arithmetic && self.of.header.kind != Kind::I {
            for list in 0..2 {
                self.sets_difference(list, [0, 0], [4, 4], [0; 2]);
            }
        }
    }

    /// §6.4.12 for the block of 4x4 at a place that may lie outside of the macroblock: the index of its reference and its vector. `now`: the block that
    /// asks, before which another must be read to be there.
    fn motion(&self, list: usize, [x, y]: [i32; 2], now: [usize; 2]) -> (i8, Vector) {
        let is_there = match (x, y) {
            (0..4, 0..4) => is_before([x as usize, y as usize], now),
            (..0, 0..) => self.near.left.is_some(),
            (0..4, ..0) => self.near.above.is_some(),
            (4.., ..0) => self.near.right.is_some(),
            (..0, ..0) => self.near.corner.is_some(),
            _ => false,
        };
        if !is_there {
            return (AWAY, [0; 2]);
        }
        let column = (4 * self.x) as i32 + x;
        let row = (4 * self.y) as i32 + y;
        let (column, row) = (column as usize, row as usize);
        let of = &self.of.desk.motion;
        let index = of.indices[list][row / 2 * 2 * self.width + column / 2];
        if index < 0 {
            return (UNUSED, [0; 2]);
        }
        (index, of.vectors[list][row * 4 * self.width + column])
    }

    /// The left, the upper and the upper right neighbour of a block so wide, or the one at the corner in the place of the last.
    fn around(&self, list: usize, [x, y]: [usize; 2], width: usize) -> [(i8, Vector); 3] {
        let now = [x, y];
        let [x, y, w] = [x, y, width].map(|of| of as i32);
        let mut c = self.motion(list, [x + w, y - 1], now);
        if c.0 == AWAY {
            c = self.motion(list, [x - 1, y - 1], now);
        }
        [
            self.motion(list, [x - 1, y], now),
            self.motion(list, [x, y - 1], now),
            c,
        ]
    }

    /// §8.4.1.3 Derivation process for luma motion vector prediction.
    fn predicts(&self, list: usize, at: [usize; 2], size: [usize; 2], index: i8) -> Vector {
        let [a, b, c] = self.around(list, at, size[0]);
        match (size, at) {
            ([4, 2], [_, 0]) if b.0 == index => return b.1,
            ([4, 2], [_, 2]) if a.0 == index => return a.1,
            ([2, 4], [0, _]) if a.0 == index => return a.1,
            ([2, 4], [2, _]) if c.0 == index => return c.1,
            _ => {}
        }
        middle([a, b, c], index)
    }

    /// P_Skip, B_Skip.
    fn skips(&mut self) -> Result<(), Wrong> {
        let is_two = self.of.header.kind == Kind::B;
        let own = self.own();
        (own.what, own.is_skipped, own.is_direct) = (What::Inter, true, is_two);
        self.has_delta = false;
        self.has_no_difference();
        if is_two {
            self.own().direct = 0xF;
            self.directs(0xF)?;
        } else {
            if self.of.lists[0].is_empty() {
                return Err(Wrong::Broken);
            }
            let [a, b, c] = self.around(0, [0, 0], 4);
            let is_still = |of: (i8, Vector)| of.0 == AWAY || of == (0, [0; 2]);
            let vector = match is_still(a) || is_still(b) {
                true => [0; 2],
                false => middle([a, b, c], 0),
            };
            self.sets_reference(0, [0, 0], [2, 2], 0);
            self.sets_vector(0, [0, 0], [4, 4], vector);
            self.sets_reference(1, [0, 0], [2, 2], UNUSED);
        }
        self.moves();
        Ok(())
    }

    /// §8.4.1.2 Derivation process for luma motion vectors for B_Skip, B_Direct_16x16 and B_Direct_8x8, of the blocks of 8x8 whose bits are set.
    fn directs(&mut self, which: u8) -> Result<(), Wrong> {
        if self.of.lists.iter().any(Vec::is_empty) {
            return Err(Wrong::Broken);
        }
        // Its motion is that of the first picture of the second list.
        if !self.of.lists[1][0].frame.has(16 * self.y) {
            return Err(Wrong::Broken);
        }
        match self.of.header.is_direct_spatial {
            true => self.directs_in_space(which),
            false => self.directs_in_time(which),
        }
        Ok(())
    }

    /// §8.4.1.2.1: the motion of the block at the same place of the first picture of the second list, by the index there and the picture's number.
    fn colocated(&self, at: [usize; 2]) -> (i8, u32, Vector) {
        let Some((of, row)) = self.of.lists[1][0].frame.motion(self.y) else {
            // It is no picture that others are made from.
            return (UNUSED, NOBODY, [0; 2]);
        };
        let [x, y] = at;
        let four = (4 * row + y) * 4 * self.width + 4 * self.x + x;
        let eight = (2 * row + y / 2) * 2 * self.width + 2 * self.x + x / 2;
        for list in 0..2 {
            let index = of.indices[list][eight];
            if index >= 0 {
                return (index, of.pictures[list][eight], of.vectors[list][four]);
            }
        }
        (UNUSED, NOBODY, [0; 2])
    }

    /// The block whose motion there stands for that of a block of 4x4: with `direct_8x8_inference_flag` that at the corner.
    fn stands(&self, [x, y]: [usize; 2]) -> [usize; 2] {
        match self.of.sequence.infers_eight {
            true => [x / 2 * 3, y / 2 * 3],
            false => [x, y],
        }
    }

    /// §8.4.1.2.2 spatial direct prediction mode.
    fn directs_in_space(&mut self, which: u8) {
        let mut indices = [UNUSED; 2];
        let mut vectors = [[0; 2]; 2];
        for list in 0..2 {
            // As for the whole macroblock, whatever of it was read before.
            let all = self.around(list, [0, 0], 4);
            let found = all.iter().map(|of| of.0).filter(|index| *index >= 0).min();
            if let Some(index) = found {
                indices[list] = index;
                vectors[list] = middle(all, index);
            }
        }
        if indices == [UNUSED; 2] {
            (indices, vectors) = ([0; 2], [[0; 2]; 2]);
        }
        let is_near = !self.of.lists[1][0].is_long;
        for eight in (0..4).filter(|i| which >> i & 1 != 0) {
            let [x, y] = [eight % 2, eight / 2];
            for (list, index) in indices.iter().enumerate() {
                self.sets_reference(list, [x, y], [1, 1], *index);
            }
            for i in 0..4 {
                let at = [2 * x + i % 2, 2 * y + i / 2];
                let (index, _, vector) = self.colocated(self.stands(at));
                let is_still = vector.iter().all(|of| (-1..=1).contains(of));
                let is_still = is_near && index == 0 && is_still;
                for (list, index) in indices.iter().enumerate() {
                    let is_zero = *index < 0 || *index == 0 && is_still;
                    let vector = if is_zero { [0; 2] } else { vectors[list] };
                    self.sets_vector(list, at, [1, 1], vector);
                }
            }
        }
    }

    /// §8.4.1.2.3 temporal direct prediction mode.
    fn directs_in_time(&mut self, which: u8) {
        for eight in (0..4).filter(|i| which >> i & 1 != 0) {
            let [x, y] = [eight % 2, eight / 2];
            let (index, picture, _) = self.colocated(self.stands([2 * x, 2 * y]));
            let first = match index {
                UNUSED => 0,
                _ => {
                    let mut all = self.of.lists[0].iter();
                    let found = all.position(|of| of.frame.number == picture);
                    found.unwrap_or(0)
                }
            };
            self.sets_reference(0, [x, y], [1, 1], first as i8);
            self.sets_reference(1, [x, y], [1, 1], 0);
            for i in 0..4 {
                let at = [2 * x + i % 2, 2 * y + i / 2];
                let (_, _, vector) = self.colocated(self.stands(at));
                let (one, other) = match self.between.factors[first] {
                    None => (vector, [0; 2]),
                    Some(factor) => {
                        let one = vector.map(|of| ((factor * i32::from(of) + 128) >> 8) as i16);
                        let other = [0, 1].map(|i| one[i].wrapping_sub(vector[i]));
                        (one, other)
                    }
                };
                self.sets_vector(0, at, [1, 1], one);
                self.sets_vector(1, at, [1, 1], other);
            }
        }
    }

    /// §8.4.2: predicts the samples of the macroblock by its motion.
    fn moves(&mut self) {
        let motion = &self.of.desk.motion;
        let indices: [[i8; 4]; 2] = std::array::from_fn(|list| {
            let row = |y: usize| {
                let row = motion.indices[list][self.eights([0, y])..].first_chunk::<2>();
                *row.expect("two blocks of 8x8")
            };
            let ([a, b], [c, d]) = (row(0), row(1));
            [a, b, c, d]
        });
        let four = |list: usize, i: usize| motion.vectors[list][self.fours([i % 4, i / 4])];
        let is_plain = (0..2).all(|list| {
            let first = four(list, 0);
            let is_one = |y: usize| {
                let row = &motion.vectors[list][self.fours([0, y])..][..4];
                row.iter().fold(true, |is, of| is & (*of == first))
            };
            let index = indices[list][0];
            indices[list] == [index; 4] && (index == UNUSED || (0..4).all(is_one))
        });
        if is_plain {
            self.own().is_plain = true;
            let of = [0, 1].map(|list| {
                let vector = self.of.desk.motion.vectors[list][self.fours([0, 0])];
                (indices[list][0], vector)
            });
            return self.compensates([0, 0], 4, of);
        }
        let vectors: [[Vector; 16]; 2] = std::array::from_fn(|list| {
            std::array::from_fn(|i| match indices[list][i % 4 / 2 + i / 8 * 2] {
                UNUSED => [0; 2],
                _ => four(list, i),
            })
        });
        let is_one = |places: &[usize]| {
            let mut all = vectors.iter();
            all.all(|of| places.iter().all(|i| of[*i] == of[places[0]]))
        };
        for (i, [x, y]) in [[0, 0], [2, 0], [0, 2], [2, 2]].into_iter().enumerate() {
            let own = [0, 1, 4, 5].map(|of| of + x + 4 * y);
            let of = |at: usize| [0, 1].map(|list| (indices[list][i], vectors[list][at]));
            if is_one(&own) {
                self.compensates([x, y], 2, of(own[0]));
            } else {
                for at in own {
                    self.compensates([at % 4, at / 4], 1, of(at));
                }
            }
        }
    }

    /// The same of a square of so many blocks of 4x4, by the index and the vector of each list.
    fn compensates(&mut self, [x, y]: [usize; 2], size: usize, of: [(i8, Vector); 2]) {
        let lists = self.of.lists;
        let is_two = of.iter().all(|of| of.0 >= 0);
        let weights = self.weights(of.map(|of| of.0));
        let mut second: Block = [[0; 16]; 16];
        let mut is_first = true;
        for (list, (index, vector)) in of.into_iter().enumerate() {
            let Ok(index) = usize::try_from(index) else {
                continue;
            };
            let from = &*lists[list][index].frame;
            // `inter` looks at three rows behind the block, each of which is two of luma where it is one of chroma.
            let end = 4 * (4 * self.y + y + size) as i32 + i32::from(vector[1] >> 2) + 8;
            if !from.has(end.clamp(0, from.height as i32 - 1) as usize) {
                self.is_lost = true;
                return;
            }
            for plane in 0..3 {
                let is_luma = plane == 0;
                let side = if is_luma { 4 } else { 2 };
                let at = [4 * self.x + x, 4 * self.y + y].map(|of| of * side);
                let size = [size * side; 2];
                let samples = inter::Plane { of: from, plane };
                // Quarters of a sample of luma are eighths of one of chroma.
                let whole = at.map(|of| of as i32 * if is_luma { 4 } else { 8 });
                let place = [0, 1].map(|i| whole[i] + i32::from(vector[i]));
                let to = &mut self.of.desk.planes[plane];
                let stride = to.stride;
                let to = &mut to.samples[at[1] * stride + at[0]..];
                let does = if is_luma { inter::luma } else { inter::chroma };
                if is_first {
                    does(samples, place, size, to, stride);
                    if let (false, Some((weights, shifts))) = (is_two, &weights) {
                        let shift = shifts[usize::from(!is_luma)];
                        inter::weigh(to, stride, size, weights[list][plane], shift);
                    }
                    continue;
                }
                does(samples, place, size, second.as_flattened_mut(), 16);
                let second = &second;
                match &weights {
                    None => inter::both(to, stride, second, size),
                    Some((weights, shifts)) => {
                        let shift = shifts[usize::from(!is_luma)];
                        let weights = [weights[0][plane], weights[1][plane]];
                        inter::weigh_both(to, stride, second, size, weights, shift);
                    }
                }
            }
            is_first = false;
        }
    }

    /// §8.4.2.3 the weights of the planes for each list and the shifts for luma and chroma, or none where the default is taken.
    fn weights(&self, [one, other]: [i8; 2]) -> Option<([[Weight; 3]; 2], [u32; 2])> {
        let index = |of: i8| usize::try_from(of).ok();
        if let Some(of) = &self.of.header.weights {
            let none = [Weight { by: 0, more: 0 }; 3];
            let of_list = |list: usize, i: i8| index(i).map_or(none, |i| of.of[list][i]);
            return Some(([of_list(0, one), of_list(1, other)], of.shift));
        }
        let (one, other) = (index(one)?, index(other)?);
        let second = self.implicit.get(one)?[other];
        // The same as the default then.
        if second == 32 {
            return None;
        }
        let same = |by| [Weight { by, more: 0 }; 3];
        Some(([same(64 - second), same(second)], [5; 2]))
    }

    // What a macroblock says.

    /// §7.3.5, of one that is not skipped.
    fn reads(&mut self) -> Result<(), Wrong> {
        let kind = self.of.header.kind;
        // `mb_type`, and that of a macroblock of samples of its own where it is one.
        let (own, intra) = match &mut self.reader {
            Reader::Lengths(bits) => {
                let all = match kind {
                    Kind::I => 0,
                    Kind::P => 5,
                    Kind::B => 23,
                };
                let code = bits.unsigned();
                (code, code.checked_sub(all))
            }
            Reader::Arithmetic(_) => self.kind(),
        };
        let Some(intra) = intra else {
            return self.reads_motion(own);
        };
        self.has_no_motion();
        match intra {
            0 => self.reads_modes(),
            1..=24 => {
                let code = intra - 1;
                let own = self.own();
                own.what = What::Sixteen;
                own.luma = if code >= 12 { 0xF } else { 0 };
                own.chroma = (code / 4 % 3) as u8;
                self.reads_chroma_mode()?;
                self.reads_quantizer()?;
                self.reads_levels()?;
                self.makes_sixteen((code % 4) as u8)
            }
            25 => self.reads_samples(),
            _ => Err(Wrong::Broken),
        }
    }

    /// Table 9-36 and Table 9-37, by the arithmetic decoder.
    fn kind(&mut self) -> (u32, Option<u32>) {
        let kind = self.of.header.kind;
        match kind {
            Kind::I => {
                let [a, b] = self.near(|of| !matches!(of.what, What::Four | What::Eight));
                (0, Some(self.kind_of_intra(3, a + b)))
            }
            Kind::P => {
                let of = self.arithmetic();
                if of.bit(14) {
                    return (0, Some(self.kind_of_intra(17, 0)));
                }
                let own = match of.bit(15) {
                    false => 3 * u32::from(of.bit(16)),
                    true => 2 - u32::from(of.bit(17)),
                };
                (own, None)
            }
            Kind::B => {
                let [a, b] = self.near(|of| !of.is_direct);
                let of = self.arithmetic();
                if !of.bit(27 + a + b) {
                    return (0, None);
                }
                if !of.bit(30) {
                    return (1 + u32::from(of.bit(32)), None);
                }
                let mut bits = u32::from(of.bit(31));
                for _ in 0..3 {
                    bits = bits << 1 | u32::from(of.bit(32));
                }
                let own = match bits {
                    0..8 => bits + 3,
                    13 => return (0, Some(self.kind_of_intra(32, 0))),
                    14 => 11,
                    15 => 22,
                    _ => (bits << 1 | u32::from(of.bit(32))) - 4,
                };
                (own, None)
            }
        }
    }

    /// The same of a macroblock of samples of its own, whose contexts begin there.
    fn kind_of_intra(&mut self, base: usize, near: usize) -> u32 {
        let is_first = base == 3;
        let of = self.arithmetic();
        if !of.bit(base + near) {
            return 0;
        }
        if of.ends() {
            return 25;
        }
        let (base, more) = if is_first {
            (base + 3, 1)
        } else {
            (base + 1, 0)
        };
        let mut kind = 1 + 12 * u32::from(of.bit(base));
        if of.bit(base + 1) {
            kind += 4 + 4 * u32::from(of.bit(base + 1 + more));
        }
        kind += 2 * u32::from(of.bit(base + 2 + more));
        kind + u32::from(of.bit(base + 2 + 2 * more))
    }

    /// I_PCM.
    fn reads_samples(&mut self) -> Result<(), Wrong> {
        let count = if self.of.sequence.has_color { 384 } else { 256 };
        let bytes = match &mut self.reader {
            Reader::Lengths(bits) => {
                let bytes = bits.rest().get(..count);
                bits.passes(count);
                bytes
            }
            Reader::Arithmetic(of) => of.passes(count),
        };
        let bytes = bytes.ok_or(Wrong::Broken)?;
        let (luma, chroma) = bytes.split_at(256);
        self.puts(0, 16, luma);
        if self.of.sequence.has_color {
            self.puts(1, 8, &chroma[..64]);
            self.puts(2, 8, &chroma[64..]);
        }
        let own = self.own();
        (own.what, own.luma, own.chroma) = (What::Raw, 0xF, 2);
        (own.dcs, own.coded, own.counts) = ([true; 3], 0xFFFF, [16; 24]);
        // §7.4.5: its quantizer is 0, and that of the next goes on from the one before.
        let quantizer = std::mem::replace(&mut self.quantizer, 0);
        let quantizers = self.quantizers();
        self.own().quantizers = quantizers;
        self.quantizer = quantizer;
        self.has_delta = false;
        Ok(())
    }

    fn puts(&mut self, plane: usize, side: usize, of: &[u8]) {
        let (x, y) = (self.x * side, self.y * side);
        let to = &mut self.of.desk.planes[plane];
        let rows = to.samples[y * to.stride..].chunks_mut(to.stride);
        for (to, of) in rows.zip(of.chunks_exact(side)) {
            to[x..x + side].copy_from_slice(of);
        }
    }

    /// Intra_4x4 and Intra_8x8.
    fn reads_modes(&mut self) -> Result<(), Wrong> {
        let has_eight = self.of.set.has_eight && self.reads_size();
        let own = self.own();
        own.has_eight = has_eight;
        own.what = if has_eight { What::Eight } else { What::Four };
        let is_constrained = self.of.set.is_constrained;
        let step = if has_eight { 4 } else { 1 };
        for i in (0..16).step_by(step) {
            let [x, y] = ORDER[i];
            // §8.3.1.1 Derivation process for Intra4x4PredMode.
            let mode = |place: Option<usize>, at: usize| {
                let of = self.beside(place)?;
                match of.what {
                    What::Inter if is_constrained => None,
                    What::Four | What::Eight => Some(of.modes[at]),
                    _ => Some(MEAN),
                }
            };
            let left = match x {
                0 => mode(self.near.left, 4 * y + 3),
                _ => Some(self.of.desk.all[self.at].modes[4 * y + x - 1]),
            };
            let above = match y {
                0 => mode(self.near.above, 12 + x),
                _ => Some(self.of.desk.all[self.at].modes[4 * y + x - 4]),
            };
            let usual = left.zip(above).map_or(MEAN, |(a, b)| a.min(b));
            let said = match &mut self.reader {
                Reader::Lengths(bits) => match bits.flag() {
                    true => None,
                    false => Some(bits.read(3) as u8),
                },
                Reader::Arithmetic(of) => match of.bit(68) {
                    true => None,
                    false => {
                        let bits = [0, 1, 2].map(|i| u8::from(of.bit(69)) << i);
                        Some(bits.iter().sum())
                    }
                },
            };
            let mode = match said {
                None => usual,
                Some(said) => said + u8::from(said >= usual),
            };
            let modes = &mut self.own().modes;
            if has_eight {
                for i in [0, 1, 4, 5] {
                    modes[4 * y + x + i] = mode;
                }
            } else {
                modes[4 * y + x] = mode;
            }
        }
        self.reads_chroma_mode()?;
        self.reads_pattern()?;
        if self.of.desk.all[self.at].luma | self.of.desk.all[self.at].chroma != 0 {
            self.reads_quantizer()?;
            self.reads_levels()?;
        } else {
            self.has_delta = false;
        }
        self.makes_small()?;
        self.makes_chroma()
    }

    /// `transform_size_8x8_flag`.
    fn reads_size(&mut self) -> bool {
        let [a, b] = self.near(|of| of.has_eight);
        match &mut self.reader {
            Reader::Lengths(bits) => bits.flag(),
            Reader::Arithmetic(of) => of.bit(399 + a + b),
        }
    }

    /// `intra_chroma_pred_mode`.
    fn reads_chroma_mode(&mut self) -> Result<(), Wrong> {
        if !self.of.sequence.has_color {
            return Ok(());
        }
        let [a, b] = self.near(|of| of.chroma_mode != 0);
        let mode = match &mut self.reader {
            Reader::Lengths(bits) => bits.unsigned(),
            Reader::Arithmetic(of) => match of.bit(64 + a + b) {
                false => 0,
                true if !of.bit(67) => 1,
                true => 2 + u32::from(of.bit(67)),
            },
        };
        if mode > 3 {
            return Err(Wrong::Broken);
        }
        self.own().chroma_mode = mode as u8;
        Ok(())
    }

    /// `coded_block_pattern`.
    fn reads_pattern(&mut self) -> Result<(), Wrong> {
        let is_intra = self.of.desk.all[self.at].is_intra();
        let has_color = self.of.sequence.has_color;
        if let Reader::Lengths(bits) = &mut self.reader {
            let code = bits.unsigned() as usize;
            let table: &[u8] = match (is_intra, has_color) {
                (true, true) => &CBP_INTRA,
                (false, true) => &CBP_INTER,
                (true, false) => &CBP_INTRA_GREY,
                (false, false) => &CBP_INTER_GREY,
            };
            let pattern = *table.get(code).ok_or(Wrong::Broken)?;
            let own = self.own();
            (own.luma, own.chroma) = (pattern & 0xF, pattern >> 4);
            return Ok(());
        }
        let [left, above] =
            [self.near.left, self.near.above].map(|of| self.beside(of).map_or(0xF, |of| of.luma));
        let mut luma = 0;
        for i in 0..4 {
            // §9.3.3.1.1.4: 1 where the block of 8x8 there has nothing.
            let a = match i % 2 {
                0 => left >> (i + 1) & 1,
                _ => luma >> (i - 1) & 1,
            };
            let b = match i / 2 {
                0 => above >> (i + 2) & 1,
                _ => luma >> (i - 2) & 1,
            };
            let context = usize::from(a == 0) + 2 * usize::from(b == 0);
            luma |= u8::from(self.arithmetic().bit(73 + context)) << i;
        }
        let mut chroma = 0;
        if has_color {
            let [a, b] = self.near(|of| of.chroma != 0);
            if self.arithmetic().bit(77 + a + 2 * b) {
                let [a, b] = self.near(|of| of.chroma == 2);
                chroma = 1 + u8::from(self.arithmetic().bit(81 + a + 2 * b));
            }
        }
        let own = self.own();
        (own.luma, own.chroma) = (luma, chroma);
        Ok(())
    }

    /// `mb_qp_delta`.
    fn reads_quantizer(&mut self) -> Result<(), Wrong> {
        let delta = match &mut self.reader {
            Reader::Lengths(bits) => bits.signed(),
            Reader::Arithmetic(of) => {
                let (mut context, mut code) = (usize::from(self.has_delta), 0);
                while of.bit(60 + context) {
                    context = 2 + (context >> 1);
                    code += 1;
                    if code > 104 {
                        return Err(Wrong::Broken);
                    }
                }
                let half = (code + 1) / 2;
                if code % 2 == 1 { half } else { -half }
            }
        };
        if !(-26..=25).contains(&delta) {
            return Err(Wrong::Broken);
        }
        self.has_delta = delta != 0;
        self.quantizer = (self.quantizer + delta + 52) % 52;
        let quantizers = self.quantizers();
        self.own().quantizers = quantizers;
        Ok(())
    }

    /// P and B macroblocks, by the number of their type.
    fn reads_motion(&mut self, kind: u32) -> Result<(), Wrong> {
        let is_two = self.of.header.kind == Kind::B;
        self.own().what = What::Inter;
        self.has_no_difference();
        // Whether all of its blocks are of 8x8 at least, so that one transform may cover each.
        let mut is_large = true;
        match (is_two, kind) {
            (true, 0) => {
                let own = self.own();
                (own.is_direct, own.direct) = (true, 0xF);
                self.directs(0xF)?;
                is_large = self.of.sequence.infers_eight;
            }
            (false, 3 | 4) | (true, 22) => is_large = self.reads_eights(is_two, kind == 4)?,
            _ => self.reads_parts(is_two, kind)?,
        }
        self.reads_pattern()?;
        if self.of.desk.all[self.at].luma != 0 && self.of.set.has_eight && is_large {
            let has_eight = self.reads_size();
            self.own().has_eight = has_eight;
        }
        let own = &self.of.desk.all[self.at];
        if own.luma | own.chroma != 0 {
            self.reads_quantizer()?;
            self.reads_levels()?;
        } else {
            self.has_delta = false;
        }
        self.moves();
        self.adds();
        Ok(())
    }

    /// Those of one or two parts: Table 7-13 and Table 7-14.
    fn reads_parts(&mut self, is_two: bool, kind: u32) -> Result<(), Wrong> {
        /// For each half, whether it has the first list (1), the second (2) or both.
        const PAIRS: [[u8; 2]; 9] = [
            [1, 1],
            [2, 2],
            [1, 2],
            [2, 1],
            [1, 3],
            [2, 3],
            [3, 1],
            [3, 2],
            [3, 3],
        ];
        let (size, uses) = match (is_two, kind) {
            (false, 0) => ([4, 4], [1, 0]),
            (false, 1) => ([4, 2], [1, 1]),
            (false, 2) => ([2, 4], [1, 1]),
            (true, 1..=3) => ([4, 4], [kind as u8, 0]),
            (true, 4..=21) => {
                let size = if kind % 2 == 0 { [4, 2] } else { [2, 4] };
                (size, PAIRS[(kind as usize - 4) / 2])
            }
            _ => return Err(Wrong::Broken),
        };
        let parts: &[[usize; 2]] = match size {
            [4, 4] => &[[0, 0]],
            [4, 2] => &[[0, 0], [0, 2]],
            _ => &[[0, 0], [2, 0]],
        };
        let halves = size.map(|of| of / 2);
        let mut indices = [[UNUSED; 2]; 2];
        for (list, indices) in indices.iter_mut().enumerate() {
            for (i, at) in parts.iter().enumerate() {
                let at = at.map(|of| of / 2);
                if uses[i] >> list & 1 != 0 {
                    // The later half has nothing yet that a context may read.
                    indices[i] = self.reads_index(list, at)?;
                }
                self.sets_reference(list, at, halves, indices[i]);
            }
        }
        for (list, indices) in indices.iter().enumerate() {
            for (at, index) in parts.iter().zip(indices) {
                if *index >= 0 {
                    self.reads_vector(list, *at, size, *index);
                }
            }
        }
        Ok(())
    }

    /// `ref_idx_l0` and `ref_idx_l1`, of the part that begins at this block of 8x8.
    fn reads_index(&mut self, list: usize, [x, y]: [usize; 2]) -> Result<i8, Wrong> {
        let count = self.of.lists[list].len();
        if count == 1 {
            return Ok(0);
        }
        let index = match &mut self.reader {
            Reader::Lengths(bits) if count == 2 => u32::from(!bits.flag()),
            Reader::Lengths(bits) => bits.unsigned(),
            Reader::Arithmetic(_) => {
                let at = self.eights([x, y]);
                // §9.3.3.1.1.6: a neighbour whose index is above 0 and was said.
                let is_far = |place: Option<usize>, eight: usize, at: Option<usize>| {
                    let (Some(place), Some(at)) = (place, at) else {
                        return false;
                    };
                    let is_said = self.of.desk.all[place].direct >> eight & 1 == 0;
                    is_said && self.of.desk.motion.indices[list][at] > 0
                };
                let left = if x == 0 {
                    self.near.left
                } else {
                    Some(self.at)
                };
                let above = if y == 0 {
                    self.near.above
                } else {
                    Some(self.at)
                };
                let a = is_far(left, 2 * y + 1 - x, at.checked_sub(1));
                let b = is_far(above, 2 * (1 - y) + x, at.checked_sub(2 * self.width));
                let mut context = usize::from(a) + 2 * usize::from(b);
                let mut index = 0;
                let of = self.arithmetic();
                while of.bit(54 + context) {
                    context = (context >> 2) + 4;
                    index += 1;
                    if index >= 32 {
                        return Err(Wrong::Broken);
                    }
                }
                index
            }
        };
        if index as usize >= count {
            return Err(Wrong::Broken);
        }
        Ok(index as i8)
    }

    /// `mvd_l0` and `mvd_l1`, and the vector by them.
    fn reads_vector(&mut self, list: usize, at: [usize; 2], size: [usize; 2], index: i8) {
        let usual = self.predicts(list, at, size, index);
        let (more, said) = match &mut self.reader {
            Reader::Lengths(bits) => ([bits.signed(), bits.signed()], [0; 2]),
            Reader::Arithmetic(_) => {
                let [x, y] = at;
                let place = self.fours(at);
                let of = &self.of.desk.differences[list];
                let left = (x > 0 || self.near.left.is_some()).then(|| of[place - 1]);
                let above =
                    (y > 0 || self.near.above.is_some()).then(|| of[place - 4 * self.width]);
                let sums = [0, 1].map(|i| {
                    let of = |of: Option<[u8; 2]>| of.map_or(0, |of| u32::from(of[i]));
                    of(left) + of(above)
                });
                let of = self.arithmetic();
                let more = [of.difference(40, sums[0]), of.difference(47, sums[1])];
                (more, more.map(|of| of.unsigned_abs().min(127) as u8))
            }
        };
        if self.of.set.is_arithmetic {
            self.sets_difference(list, at, size, said);
        }
        let vector = [0, 1].map(|i| usual[i].wrapping_add(more[i] as i16));
        self.sets_vector(list, at, size, vector);
    }

    /// Four blocks of 8x8, each of which says how it is parted: Table 7-17 and Table 7-18. Whether one transform may cover each.
    fn reads_eights(&mut self, is_two: bool, is_first: bool) -> Result<bool, Wrong> {
        const DIRECT: u32 = 0;
        let mut kinds = [0; 4];
        for kind in &mut kinds {
            *kind = match &mut self.reader {
                Reader::Lengths(bits) => bits.unsigned(),
                Reader::Arithmetic(of) if is_two => of.part_of_b(),
                Reader::Arithmetic(of) => of.part_of_p(),
            };
            if *kind > if is_two { 12 } else { 3 } {
                return Err(Wrong::Broken);
            }
        }
        let is_direct = |kind: u32| is_two && kind == DIRECT;
        // The lists of each, and the size of its parts.
        let of = |kind: u32| -> (u8, [usize; 2]) {
            match (is_two, kind) {
                (false, 0) => (1, [2, 2]),
                (false, 1) => (1, [2, 1]),
                (false, 2) => (1, [1, 2]),
                (false, _) => (1, [1, 1]),
                (true, 1..=3) => (kind as u8, [2, 2]),
                (true, 4) => (1, [2, 1]),
                (true, 5) => (1, [1, 2]),
                (true, 6) => (2, [2, 1]),
                (true, 7) => (2, [1, 2]),
                (true, 8) => (3, [2, 1]),
                (true, 9) => (3, [1, 2]),
                (true, 10..) => (kind as u8 - 9, [1, 1]),
                (true, _) => (0, [1, 1]),
            }
        };
        let which = (0..4).fold(0, |all, i| all | u8::from(is_direct(kinds[i])) << i);
        if which != 0 {
            self.own().direct = which;
            self.directs(which)?;
        }
        let mut indices = [[UNUSED; 4]; 2];
        for (list, indices) in indices.iter_mut().enumerate() {
            for (i, kind) in kinds.iter().enumerate() {
                let at = [i % 2, i / 2];
                if is_direct(*kind) {
                    continue;
                }
                if of(*kind).0 >> list & 1 != 0 {
                    indices[i] = if is_first {
                        0
                    } else {
                        self.reads_index(list, at)?
                    };
                }
                self.sets_reference(list, at, [1, 1], indices[i]);
            }
        }
        for (list, indices) in indices.iter().enumerate() {
            for (i, kind) in kinds.iter().enumerate() {
                if indices[i] < 0 {
                    continue;
                }
                let [w, h] = of(*kind).1;
                for y in (0..2).step_by(h) {
                    for x in (0..2).step_by(w) {
                        let at = [i % 2 * 2 + x, i / 2 * 2 + y];
                        self.reads_vector(list, at, [w, h], indices[i]);
                    }
                }
            }
        }
        let infers = self.of.sequence.infers_eight;
        let is_whole = |kind: &u32| match is_direct(*kind) {
            true => infers,
            false => of(*kind).1 == [2, 2],
        };
        Ok(kinds.iter().all(is_whole))
    }

    // The levels.

    /// §7.3.5.3 Residual data syntax.
    fn reads_levels(&mut self) -> Result<(), Wrong> {
        let own = self.of.desk.all[self.at];
        let is_intra = own.is_intra();
        let set = self.of.set;
        let list = if is_intra { 0 } else { 3 };
        let quantizers = own.quantizers.map(usize::from);
        let factors = &set.four[list][quantizers[0]];
        let is_sixteen = own.what == What::Sixteen;
        if is_sixteen {
            let mut all = [0; 16];
            let count = self.levels_of::<DC, 16>(0, |i, level| all[ZIGZAG[i] as usize] = level)?;
            if count > 0 {
                self.own().dcs[0] = true;
                let all = transform::luma_dc(all, factors[0]);
                // By rows of blocks, as the matrix of them stands.
                for (i, dc) in all.into_iter().enumerate() {
                    self.levels.four[i][0] = dc;
                }
                self.levels.has[0] = 0xFFFF;
                self.levels.flat[0] = 0xFFFF;
            }
        }
        for eight in (0..4).filter(|i| own.luma >> i & 1 != 0) {
            if own.has_eight {
                self.reads_eight(eight, &set.eight[usize::from(!is_intra)][quantizers[0]])?;
                continue;
            }
            for [x, y] in ORDER.into_iter().skip(4 * eight).take(4) {
                let at = 4 * y + x;
                let mut block = [0; 16];
                let mut last = 0;
                let mut gives = |i: usize, level: i32| {
                    let to = usize::from(ZIGZAG[i & 15]);
                    block[to] = scaled(level, factors[to]);
                    last = last.max(i);
                };
                let count = match is_sixteen {
                    true => self.levels_of::<AC, 15>(at, |i, level| gives(i + 1, level))?,
                    false => self.levels_of::<FOUR, 16>(at, &mut gives)?,
                };
                self.own().counts[at] = count;
                if count == 0 {
                    continue;
                }
                self.own().coded |= 1 << at;
                if is_sixteen {
                    block[0] = self.levels.four[at][0];
                }
                self.levels.four[at] = block;
                self.levels.has[0] |= 1 << at;
                match last {
                    0 => self.levels.flat[0] |= 1 << at,
                    _ => self.levels.flat[0] &= !(1 << at),
                }
            }
        }
        if own.chroma != 0 {
            self.reads_chroma_levels(list, [quantizers[1], quantizers[2]], own.chroma == 2)?;
        }
        Ok(())
    }

    fn reads_chroma_levels(
        &mut self,
        list: usize,
        quantizers: [usize; 2],
        has_more: bool,
    ) -> Result<(), Wrong> {
        let set = self.of.set;
        for c in 0..2 {
            let factors = &set.four[list + 1 + c][quantizers[c]];
            let mut all = [0; 4];
            let count = self.levels_of::<CHROMA_DC, 4>(c, |i, level| all[i & 3] = level)?;
            if count > 0 {
                self.own().dcs[1 + c] = true;
                let all = transform::chroma_dc(all, factors[0]);
                for (i, dc) in all.into_iter().enumerate() {
                    self.levels.chroma[4 * c + i][0] = dc;
                }
                self.levels.has[1 + c] = 0xF;
                self.levels.flat[1 + c] = 0xF;
            }
        }
        for c in (0..2).filter(|_| has_more) {
            let factors = &set.four[list + 1 + c][quantizers[c]];
            for i in 0..4 {
                let mut block = [0; 16];
                let count = self.levels_of::<CHROMA_AC, 15>(4 * c + i, |i, level| {
                    let to = usize::from(ZIGZAG[(i + 1) & 15]);
                    block[to] = scaled(level, factors[to]);
                })?;
                self.own().counts[16 + 4 * c + i] = count;
                if count > 0 {
                    block[0] = self.levels.chroma[4 * c + i][0];
                    self.levels.chroma[4 * c + i] = block;
                    self.levels.has[1 + c] |= 1 << i;
                    self.levels.flat[1 + c] &= !(1 << i);
                }
            }
        }
        Ok(())
    }

    /// A block of 8x8, by its number.
    fn reads_eight(&mut self, eight: usize, factors: &[i32; 64]) -> Result<(), Wrong> {
        let [x, y] = [eight % 2 * 2, eight / 2 * 2];
        let at = 4 * y + x;
        let own = [at, at + 1, at + 4, at + 5];
        let (mut last, mut count) = (0, 0);
        let mut block = std::mem::replace(&mut self.levels.eight[eight], [0; 64]);
        let mut gives = |i: usize, level: i32| {
            let to = usize::from(ZIGZAG_8X8[i & 63]);
            block[to] = scaled_eight(level, factors[to]);
            last = last.max(i);
        };
        if let Reader::Arithmetic(of) = &mut self.reader {
            count = of.block::<EIGHT, 64>(gives);
            // Its flag is said to be 1 whatever it has.
            for at in own {
                self.of.desk.all[self.at].counts[at] = 1;
            }
        } else {
            for (i, at) in own.into_iter().enumerate() {
                let more = self.levels_of::<FOUR, 16>(at, |of, level| gives(4 * of + i, level))?;
                self.own().counts[at] = more;
                count += usize::from(more);
            }
        }
        self.levels.eight[eight] = block;
        if count > 0 {
            for at in own {
                self.own().coded |= 1 << at;
            }
            self.levels.has[0] |= 1 << eight;
            if last == 0 {
                self.levels.flat[0] |= 1 << eight;
            }
        }
        Ok(())
    }

    /// The levels of a block of 4x4, or of the DC of chroma of a plane: how many there are.
    #[inline]
    fn levels_of<const CAT: usize, const MOST: usize>(
        &mut self,
        at: usize,
        gives: impl FnMut(usize, i32),
    ) -> Result<u8, Wrong> {
        let own = &self.of.desk.all[self.at];
        // Those at the left and above, as far as they are there: how many coefficients they have.
        let count = |place: Option<usize>, at: usize| self.beside(place).map(|of| of.counts[at]);
        let [left, above] = match CAT {
            CHROMA_DC => [self.near.left, self.near.above]
                .map(|place| self.beside(place).map(|of| u8::from(of.dcs[1 + at]))),
            CHROMA_AC => {
                let i = 16 + at;
                [
                    match at % 2 {
                        0 => count(self.near.left, i + 1),
                        _ => Some(own.counts[i - 1]),
                    },
                    match at % 4 / 2 {
                        0 => count(self.near.above, i + 2),
                        _ => Some(own.counts[i - 2]),
                    },
                ]
            }
            DC if self.of.set.is_arithmetic => [self.near.left, self.near.above]
                .map(|place| self.beside(place).map(|of| u8::from(of.dcs[0]))),
            _ => [
                match at % 4 {
                    0 => count(self.near.left, at + 3),
                    _ => Some(own.counts[at - 1]),
                },
                match at / 4 {
                    0 => count(self.near.above, at + 12),
                    _ => Some(own.counts[at - 4]),
                },
            ],
        };
        let is_intra = own.is_intra();
        match &mut self.reader {
            Reader::Lengths(bits) => {
                let near = match (CAT, left, above) {
                    (CHROMA_DC, ..) => Near::ChromaDc,
                    (_, Some(a), Some(b)) => Near::Of((a + b + 1) >> 1),
                    (_, a, b) => Near::Of(a.or(b).unwrap_or(0)),
                };
                cavlc::block::<MOST>(bits, near, gives)
            }
            Reader::Arithmetic(of) => {
                let [a, b] = [left, above].map(|of| usize::from(of.map_or(is_intra, |of| of != 0)));
                if !of.bit(CODED[CAT] + a + 2 * b) {
                    return Ok(0);
                }
                Ok(of.block::<CAT, MOST>(gives) as u8)
            }
        }
    }

    // The samples.

    /// §8.3: whether the samples of a macroblock may be read for one that is predicted by its neighbours.
    fn lends(&self, place: Option<usize>) -> bool {
        let is_constrained = self.of.set.is_constrained;
        self.beside(place)
            .is_some_and(|of| !is_constrained || of.is_intra())
    }

    /// Which samples are there for a block of so many blocks of 4x4.
    fn samples(&self, [x, y]: [usize; 2], width: usize) -> Beside {
        let [left, above, right, corner] = [
            self.near.left,
            self.near.above,
            self.near.right,
            self.near.corner,
        ]
        .map(|place| self.lends(place));
        Beside {
            left: x > 0 || left,
            above: y > 0 || above,
            right: match y {
                0 if x + width < 4 => above,
                0 => right,
                _ => x + width < 4 && is_before([x + width, y - 1], [x, y]),
            },
            corner: match (x, y) {
                (0, 0) => corner,
                (0, _) => left,
                (_, 0) => above,
                _ => true,
            },
        }
    }

    fn place(&mut self, plane: usize, [x, y]: [usize; 2]) -> Place<'_> {
        let side = if plane == 0 { 16 } else { 8 };
        let to = &mut self.of.desk.planes[plane];
        Place {
            stride: to.stride,
            at: (self.y * side + y) * to.stride + self.x * side + x,
            plane: &mut to.samples,
        }
    }

    /// Intra_4x4 or Intra_8x8, a block after the other, each by what the one before it came to.
    fn makes_small(&mut self) -> Result<(), Wrong> {
        let own = self.of.desk.all[self.at];
        let step = if own.has_eight { 4 } else { 1 };
        for i in (0..16).step_by(step) {
            let [x, y] = ORDER[i];
            let mode = own.modes[4 * y + x];
            let beside = self.samples([x, y], if own.has_eight { 2 } else { 1 });
            if !intra::may_be(mode, beside) {
                return Err(Wrong::Broken);
            }
            let mut place = self.place(0, [4 * x, 4 * y]);
            if own.has_eight {
                intra::eight(&mut place, mode, beside);
                self.adds_eight(i / 4);
            } else {
                intra::four(&mut place, mode, beside);
                self.adds_four(4 * y + x);
            }
        }
        self.levels.has[0] = 0;
        self.levels.flat[0] = 0;
        Ok(())
    }

    fn makes_sixteen(&mut self, mode: u8) -> Result<(), Wrong> {
        let beside = self.samples([0, 0], 4);
        if !intra::sixteen(&mut self.place(0, [0, 0]), mode, beside) {
            return Err(Wrong::Broken);
        }
        self.adds_luma();
        self.makes_chroma()
    }

    fn makes_chroma(&mut self) -> Result<(), Wrong> {
        if !self.of.sequence.has_color {
            return Ok(());
        }
        let beside = self.samples([0, 0], 4);
        let mode = self.of.desk.all[self.at].chroma_mode;
        for plane in 1..3 {
            if !intra::chroma(&mut self.place(plane, [0, 0]), mode, beside) {
                return Err(Wrong::Broken);
            }
        }
        self.adds_chroma();
        Ok(())
    }

    /// Adds what the levels say to what was predicted by motion.
    fn adds(&mut self) {
        self.adds_luma();
        self.adds_chroma();
    }

    fn adds_luma(&mut self) {
        if self.of.desk.all[self.at].has_eight {
            (0..4).for_each(|i| self.adds_eight(i));
        } else {
            (0..16).for_each(|i| self.adds_four(i));
        }
        self.levels.has[0] = 0;
        self.levels.flat[0] = 0;
    }

    /// The block of 4x4 at this place in the rows of them.
    #[inline]
    fn adds_four(&mut self, at: usize) {
        if self.levels.has[0] >> at & 1 == 0 {
            return;
        }
        let is_flat = self.levels.flat[0] >> at & 1 != 0;
        let from = (16 * self.y + at / 4 * 4, 16 * self.x + at % 4 * 4);
        let to = &mut self.of.desk.planes[0];
        let samples = &mut to.samples[from.0 * to.stride + from.1..];
        let block = &mut self.levels.four[at];
        if is_flat {
            transform::adds_flat::<4>(std::mem::take(&mut block[0]), samples, to.stride);
        } else {
            transform::adds_four(block, samples, to.stride);
        }
    }

    fn adds_eight(&mut self, eight: usize) {
        if self.levels.has[0] >> eight & 1 == 0 {
            return;
        }
        let is_flat = self.levels.flat[0] >> eight & 1 != 0;
        let from = (16 * self.y + eight / 2 * 8, 16 * self.x + eight % 2 * 8);
        let to = &mut self.of.desk.planes[0];
        let samples = &mut to.samples[from.0 * to.stride + from.1..];
        let block = &mut self.levels.eight[eight];
        if is_flat {
            transform::adds_flat::<8>(std::mem::take(&mut block[0]), samples, to.stride);
        } else {
            transform::adds_eight(block, samples, to.stride);
        }
    }

    fn adds_chroma(&mut self) {
        for plane in 1..3 {
            let (has, flat) = (self.levels.has[plane], self.levels.flat[plane]);
            for i in (0..4).filter(|i| has >> i & 1 != 0) {
                let from = (8 * self.y + i / 2 * 4, 8 * self.x + i % 2 * 4);
                let to = &mut self.of.desk.planes[plane];
                let samples = &mut to.samples[from.0 * to.stride + from.1..];
                let block = &mut self.levels.chroma[4 * (plane - 1) + i];
                if flat >> i & 1 != 0 {
                    transform::adds_flat::<4>(std::mem::take(&mut block[0]), samples, to.stride);
                } else {
                    transform::adds_four(block, samples, to.stride);
                }
            }
            (self.levels.has[plane], self.levels.flat[plane]) = (0, 0);
        }
    }
}

/// §8.5.12.1 Scaling process for residual 4x4 transform coefficients, by a factor that has the shift of its quantizer in it.
#[inline(always)]
fn scaled(level: i32, factor: i32) -> i32 {
    level.wrapping_mul(factor).wrapping_add(8) >> 4
}

/// §8.5.13 the same of 8x8.
#[inline(always)]
fn scaled_eight(level: i32, factor: i32) -> i32 {
    level.wrapping_mul(factor).wrapping_add(32) >> 6
}

/// §8.4.1.3.1 Derivation process for median luma motion vector prediction.
fn middle([a, b, c]: [(i8, Vector); 3], index: i8) -> Vector {
    if b.0 == AWAY && c.0 == AWAY && a.0 != AWAY {
        return a.1;
    }
    let mut same = [a, b, c].into_iter().filter(|of| of.0 == index);
    if let (Some(one), None) = (same.next(), same.next()) {
        return one.1;
    }
    std::array::from_fn(|i| {
        let [a, b, c] = [a.1[i], b.1[i], c.1[i]];
        a.max(b).min(a.min(b).max(c))
    })
}
