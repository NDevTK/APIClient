//! §2.4.1.7 "Side information" of a frame, and the scale factors that stand before the lines of a granule.

use super::tables::{LONG, MIXED, PARTS, SHORT};
use super::{Header, quarters};
use crate::Wrong;
use crate::bits::Bits;

/// "block_type".
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Block {
    #[default]
    Long,
    Starts,
    Short,
    Stops,
}

/// Of one channel of a granule.
#[derive(Clone, Copy, Debug, Default)]
pub struct Granule {
    /// "part2_3_length": how many bits its scale factors and its lines have.
    pub length: usize,
    /// "big_values": how many pairs of lines have a book.
    pub pairs: usize,
    gain: i32,
    /// "scalefac_compress".
    pub lengths: u32,
    pub block: Block,
    is_mixed: bool,
    /// "table_select", and how many bands of `bands` the first two of these have.
    pub books: [u8; 3],
    pub regions: [usize; 2],
    /// "subblock_gain".
    gains: [i32; 3],
    is_raised: bool,
    /// "scalefac_scale": how many quarters of a power of two each step of a scale factor has, as a shift.
    step: u32,
    /// Whether what is behind the pairs has the flat book.
    pub is_flat: bool,
    /// "scfsi": which parts of the scale factors are those of the first granule, the first the highest of four bits.
    same: u8,
    /// How many lines each band has, and how many of these are of long blocks.
    pub bands: &'static [u8],
    pub long: usize,
}

pub struct Side {
    /// "main_data_begin": how many bytes before this frame's own its lines begin.
    pub begins: usize,
    pub granules: [[Granule; 2]; 2],
}

impl Side {
    pub fn read(bits: &mut Bits<'_>, header: &Header) -> Result<Side, Wrong> {
        let channels = header.channels();
        let mut same = 0;
        let begins = match header.is_first {
            true => {
                let begins = bits.take(9);
                bits.skip(if header.is_mono { 5 } else { 3 });
                same = bits.take(4 * channels as u32);
                begins
            }
            false => {
                let begins = bits.take(8);
                bits.skip(channels as u32);
                begins
            }
        };
        let mut granules = [[Granule::default(); 2]; 2];
        for (at, granule) in granules[..header.granules()].iter_mut().enumerate() {
            for (channel, own) in granule[..channels].iter_mut().enumerate() {
                *own = Granule::read(bits, header)?;
                if at == 1 && own.block != Block::Short {
                    own.same = (same >> (4 * (channels - 1 - channel)) & 15) as u8;
                }
            }
        }
        match bits.is_over() {
            true => Err(Wrong::Broken),
            false => Ok(Side {
                begins: begins as usize,
                granules,
            }),
        }
    }
}

impl Granule {
    fn read(bits: &mut Bits<'_>, header: &Header) -> Result<Granule, Wrong> {
        // MPEG 2.5 has two rates more than there are tables of their own.
        let pace = header.pace.saturating_sub(1);
        let mut own = Granule {
            length: bits.take(12) as usize,
            pairs: bits.take(9) as usize,
            gain: bits.take(8) as i32,
            lengths: bits.take(if header.is_first { 4 } else { 9 }),
            bands: LONG[pace],
            long: LONG[pace].len(),
            ..Granule::default()
        };
        if own.pairs > super::LINES / 2 {
            return Err(Wrong::Broken);
        }
        if bits.flag() {
            own.block = match bits.take(2) {
                0 => return Err(Wrong::Broken),
                1 => Block::Starts,
                2 => Block::Short,
                _ => Block::Stops,
            };
            own.is_mixed = bits.flag();
            own.regions = [8, usize::MAX];
            if own.block == Block::Short {
                (own.bands, own.long) = match own.is_mixed {
                    true => (MIXED[pace], if header.is_first { 8 } else { 6 }),
                    false => (SHORT[pace], 0),
                };
                own.regions[0] = if own.is_mixed { 8 } else { 9 };
            }
            own.books = [bits.take(5) as u8, bits.take(5) as u8, 0];
            own.gains = [(); 3].map(|()| bits.take(3) as i32);
        } else {
            own.books = [(); 3].map(|()| bits.take(5) as u8);
            own.regions = [bits.take(4) as usize + 1, bits.take(3) as usize + 1];
        }
        own.is_raised = match header.is_first {
            true => bits.flag(),
            false => own.lengths >= 500,
        };
        own.step = 1 + bits.take(1);
        own.is_flat = bits.flag();
        Ok(own)
    }

    /// How many of its 32 bands are of long blocks where the others are of short ones.
    pub fn long_bands(&self, header: &Header) -> usize {
        match self.is_mixed {
            true if header.pace == 2 => 4,
            true => 2,
            false => 0,
        }
    }

    /// §2.4.3.4.6: by what the lines of each band are to be taken. `places`: its scale factors, which stay for the next granule and say where a band lies
    /// between the two channels that share it; 255 is none.
    pub fn scales(
        &self,
        bits: &mut Bits<'_>,
        header: &Header,
        is_right: bool,
        places: &mut [u8; 40],
    ) -> [f32; 40] {
        let count = self.bands.len();
        let form = match self.long {
            0 => 2,
            long if long < count => 1,
            _ => 0,
        };
        let is_place = is_right && header.is_shared;
        let (lengths, parts, same) = match header.is_first {
            true => {
                /// Table of "slen1" and "slen2", the first by four.
                const LENGTHS: [u8; 16] = [0, 1, 2, 3, 12, 5, 6, 7, 9, 10, 11, 13, 14, 15, 18, 19];
                let both = LENGTHS[self.lengths as usize];
                let (one, two) = (both >> 2, both & 3);
                ([one, one, two, two], &PARTS[form][..4], self.same)
            }
            false => {
                let (lengths, row) = low_lengths(self.lengths, is_place);
                (lengths, &PARTS[form][4 * row + 4..4 * row + 8], 0)
            }
        };
        let mut all = [0i32; 40];
        let mut at = 0;
        for (part, (length, size)) in lengths.iter().zip(parts).enumerate() {
            let most = (1u32 << length) - 1;
            for (place, own) in places[at..]
                .iter_mut()
                .zip(&mut all[at..])
                .take(usize::from(*size))
            {
                if same & 8 >> part == 0 {
                    let read = bits.take(u32::from(*length));
                    let is_none = !header.is_first && *length > 0 && read == most;
                    *own = read as i32;
                    *place = if is_none { 255 } else { read as u8 };
                } else {
                    *own = i32::from(*place);
                }
            }
            at += usize::from(*size);
        }
        all[at..].fill(0);
        if self.long < count {
            for (at, own) in all[self.long..count].iter_mut().enumerate() {
                *own += self.gains[at % 3] << (3 - self.step);
            }
        } else if self.is_raised {
            /// Table B.6 "Layer III preemphasis", from band 11 on.
            const RAISED: [i32; 10] = [1, 1, 1, 1, 2, 2, 3, 3, 3, 2];
            for (own, more) in all[11..].iter_mut().zip(RAISED) {
                *own += more;
            }
        }
        // The window of `synthesis` has half of the size that its numbers say.
        let gain = self.gain - 214 - if header.is_sum { 2 } else { 0 };
        all.map(|own| quarters(gain - (own << self.step)))
    }
}

/// ISO/IEC 13818-3 §2.4.3.2: how long the scale factors of the four parts are, and in which row of `PARTS` behind that of MPEG-1 these are.
fn low_lengths(lengths: u32, is_place: bool) -> ([u8; 4], usize) {
    const WAYS: [[u32; 4]; 6] = [
        [5, 5, 4, 4],
        [5, 5, 4, 1],
        [4, 3, 1, 1],
        [5, 6, 6, 1],
        [4, 4, 4, 1],
        [4, 3, 1, 1],
    ];
    let mut left = lengths >> u32::from(is_place);
    let mut row = if is_place { 3 } else { 0 };
    loop {
        let ways = WAYS[row];
        let all: u32 = ways.iter().product();
        if left < all || row % 3 == 2 {
            let mut own = [0; 4];
            for (own, ways) in own.iter_mut().zip(ways).rev() {
                *own = (left % ways) as u8;
                left /= ways;
            }
            return (own, row);
        }
        (left, row) = (left - all, row + 1);
    }
}
