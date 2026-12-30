//! Vorbis I (Xiph.Org Foundation, 4 July 2020). A packet makes the samples from the middle of the block before it up to the middle of its own.

mod book;
mod floor;
mod residue;

use crate::low::Low;
use crate::mdct::Mdct;
use crate::{Sound, Wrong};
use book::{Book, ilog};
use floor::{Floor, decibels};
use residue::Residue;

/// §4.2.4 Mappings
struct Mapping {
    /// The channels that are coded as how loud both are and how far they are apart.
    couples: Vec<[usize; 2]>,
    /// Which submap each channel is of, and the floor and the residue of each submap.
    of: Vec<usize>,
    submaps: Vec<[usize; 2]>,
}

struct Mode {
    is_long: bool,
    mapping: usize,
}

/// Blocks of one of the two sizes.
struct Block {
    mdct: Mdct,
    /// §4.3.1: how it begins, up to its middle.
    slope: Vec<f32>,
}

pub struct Vorbis {
    rate: u32,
    channels: usize,
    blocks: [Block; 2],
    books: Vec<Book>,
    floors: Vec<Floor>,
    residues: Vec<Residue>,
    mappings: Vec<Mapping>,
    modes: Vec<Mode>,
    decibels: [f32; 256],
    /// The second half of the last block, of each channel.
    last: Option<Vec<Vec<f32>>>,
}

/// The three packets with which a stream begins, as Matroska keeps them (Matroska codec specifications, A_VORBIS): two sizes, each in bytes of 255 and one of less, and
/// the packets.
pub fn headers(record: &[u8]) -> Option<[&[u8]; 3]> {
    let (count, mut rest) = record.split_first()?;
    let mut sizes = [0usize; 2];
    if *count != 2 {
        return None;
    }
    for size in &mut sizes {
        loop {
            let (byte, more) = rest.split_first()?;
            rest = more;
            *size += usize::from(*byte);
            if *byte < 255 {
                break;
            }
        }
    }
    let (first, rest) = rest.split_at_checked(sizes[0])?;
    let (second, third) = rest.split_at_checked(sizes[1])?;
    Some([first, second, third])
}

impl Block {
    fn new(size: u32) -> Block {
        let half = 1usize << (size - 1);
        let slope = |at: usize| {
            use std::f64::consts::FRAC_PI_2;
            let own = math::sin((at as f64 + 0.5) / half as f64 * FRAC_PI_2);
            math::sin(FRAC_PI_2 * own * own) as f32
        };
        Block {
            mdct: Mdct::new(half),
            slope: (0..half).map(slope).collect(),
        }
    }

    fn half(&self) -> usize {
        self.slope.len()
    }
}

/// §4.2.1 Common header decode
fn header(packet: &[u8], kind: u8) -> Option<Low<'_>> {
    let rest = packet.strip_prefix(&[kind])?.strip_prefix(b"vorbis")?;
    Some(Low::new(rest))
}

impl Vorbis {
    pub fn new(record: &[u8]) -> Result<Vorbis, Wrong> {
        let [first, _, third] = headers(record).ok_or(Wrong::Broken)?;
        let (rate, channels, sizes) = identified(first).ok_or(Wrong::Broken)?;
        if channels > 8 {
            return Err(Wrong::Unknown("more than eight channels"));
        }
        let mut bits = header(third, 5).ok_or(Wrong::Broken)?;
        let bits = &mut bits;
        let count = bits.take(8).ok_or(Wrong::Broken)? + 1;
        let mut room = book::MOST;
        let books = (0..count).map(|_| Book::read(bits, &mut room));
        let books: Vec<Book> = books.collect::<Result<_, _>>()?;
        let mut own = Vorbis {
            rate,
            channels,
            blocks: sizes.map(Block::new),
            books,
            floors: Vec::new(),
            residues: Vec::new(),
            mappings: Vec::new(),
            modes: Vec::new(),
            decibels: decibels(),
            last: None,
        };
        own.setup(bits).ok_or(Wrong::Broken)?;
        Ok(own)
    }

    /// §4.2.4 Setup header, behind its books
    fn setup(&mut self, bits: &mut Low<'_>) -> Option<()> {
        for _ in 0..bits.take(6)? + 1 {
            bits.take(16).filter(|of| *of == 0)?;
        }
        for _ in 0..bits.take(6)? + 1 {
            self.floors.push(Floor::read(bits, self.books.len())?);
        }
        for _ in 0..bits.take(6)? + 1 {
            self.residues.push(Residue::read(bits, &self.books)?);
        }
        for _ in 0..bits.take(6)? + 1 {
            let mapping = self.mapping(bits)?;
            self.mappings.push(mapping);
        }
        for _ in 0..bits.take(6)? + 1 {
            let is_long = bits.flag()?;
            bits.take(32).filter(|of| *of == 0)?;
            let mapping = bits.take(8)? as usize;
            self.mappings.get(mapping)?;
            self.modes.push(Mode { is_long, mapping });
        }
        bits.flag()?.then_some(())
    }

    fn mapping(&self, bits: &mut Low<'_>) -> Option<Mapping> {
        bits.take(16).filter(|kind| *kind == 0)?;
        let submaps = if bits.flag()? {
            bits.take(4)? as usize + 1
        } else {
            1
        };
        let mut couples = Vec::new();
        if bits.flag()? {
            let wide = ilog(self.channels - 1);
            for _ in 0..bits.take(8)? + 1 {
                let own = [bits.take(wide)? as usize, bits.take(wide)? as usize];
                if own[0] == own[1] || own.iter().any(|of| *of >= self.channels) {
                    return None;
                }
                couples.push(own);
            }
        }
        bits.take(2).filter(|of| *of == 0)?;
        let mut of = vec![0; self.channels];
        if submaps > 1 {
            for of in &mut of {
                *of = bits.take(4).filter(|of| (*of as usize) < submaps)? as usize;
            }
        }
        let own = (0..submaps).map(|_| {
            bits.take(8)?;
            let [floor, residue] = [bits.take(8)? as usize, bits.take(8)? as usize];
            let is_there = floor < self.floors.len() && residue < self.residues.len();
            is_there.then_some([floor, residue])
        });
        let submaps = own.collect::<Option<_>>()?;
        Some(Mapping {
            couples,
            of,
            submaps,
        })
    }

    /// How many samples a packet has on each side of its middle, or none of one that is no sound. Two packets have half of what both have between them.
    pub fn half(&self, packet: &[u8]) -> Option<usize> {
        let mut bits = Low::new(packet);
        let mode = self.mode(&mut bits)?;
        Some(self.blocks[usize::from(mode.is_long)].half())
    }

    /// §4.3.1 packet type, mode and window decode, but for the windows.
    fn mode(&self, bits: &mut Low<'_>) -> Option<&Mode> {
        if bits.flag()? {
            return None;
        }
        let mode = bits.take(ilog(self.modes.len() - 1))?;
        self.modes.get(mode as usize)
    }

    pub fn rate(&self) -> u32 {
        self.rate
    }

    /// The samples behind those of the packet before it: none of the first, and none of one that is no sound.
    pub fn decode(&mut self, packet: &[u8]) -> Result<Sound, Wrong> {
        let mut bits = Low::new(packet);
        let channels = self.block(&mut bits).ok_or(Wrong::Broken)?;
        Ok(Sound {
            rate: self.rate,
            channels: crate::placed(channels),
        })
    }

    /// §4.3 Audio packet decode and synthesis
    fn block(&mut self, bits: &mut Low<'_>) -> Option<Vec<Vec<f32>>> {
        let mode = self.mode(bits)?;
        let block = &self.blocks[usize::from(mode.is_long)];
        let is_full = match mode.is_long {
            true => [bits.flag()?, bits.flag()?],
            false => [true; 2],
        };
        let lines = self.lines(bits, &self.mappings[mode.mapping], block.half());
        let half = block.half();
        let mut own = vec![0.0; 2 * half];
        let mut all = Vec::with_capacity(self.channels);
        let mut next = Vec::with_capacity(self.channels);
        for (channel, lines) in lines.iter().enumerate() {
            match lines {
                Some(lines) => block.mdct.inverse(lines, 1.0, &mut own),
                None => own.fill(0.0),
            }
            let (first, second) = own.split_at_mut(half);
            self.shapes(first.iter_mut(), is_full[0], block);
            self.shapes(second.iter_mut().rev(), is_full[1], block);
            let before = self.last.as_ref().map(|last| &last[channel]);
            all.push(before.map_or_else(Vec::new, |before| laps(before, first)));
            next.push(second.to_vec());
        }
        self.last = Some(next);
        Some(all)
    }

    /// One half of a block, from its outer end on, as its window lets it be heard.
    fn shapes<'a>(&self, own: impl Iterator<Item = &'a mut f32>, is_full: bool, block: &Block) {
        let slope = match is_full {
            true => &block.slope,
            false => &self.blocks[0].slope,
        };
        let flat = (block.half() - slope.len()) / 2;
        let ones = std::iter::repeat(&1.0);
        let all = std::iter::repeat_n(&0.0, flat).chain(slope).chain(ones);
        own.zip(all).for_each(|(own, by)| *own *= by);
    }

    /// The lines of each channel, or none of one that is silent.
    fn lines(&self, bits: &mut Low<'_>, mapping: &Mapping, count: usize) -> Vec<Option<Vec<f32>>> {
        let floors = mapping.of.iter().map(|submap| {
            let floor = &self.floors[mapping.submaps[*submap][0]];
            floor.hears(bits, &self.books).map(|said| (floor, said))
        });
        let floors: Vec<_> = floors.collect();
        // §4.3.3 nonzero vector propagate
        let mut is_silent: Vec<bool> = floors.iter().map(Option::is_none).collect();
        for [one, other] in &mapping.couples {
            let both = is_silent[*one] && is_silent[*other];
            (is_silent[*one], is_silent[*other]) = (both, both);
        }
        let mut all: Vec<Option<Vec<f32>>> = vec![None; self.channels];
        for (submap, [_, residue]) in mapping.submaps.iter().enumerate() {
            let own = (0..self.channels).filter(|channel| mapping.of[*channel] == submap);
            let own: Vec<usize> = own.collect();
            let lines = own
                .iter()
                .map(|of| (!is_silent[*of]).then(|| vec![0.0; count]));
            let mut lines: Vec<_> = lines.collect();
            self.residues[*residue].decode(bits, &self.books, &mut lines);
            for (channel, lines) in own.into_iter().zip(lines) {
                all[channel] = lines;
            }
        }
        for couple in mapping.couples.iter().rev() {
            let own = all.get_disjoint_mut(*couple).expect("they are two");
            if let [Some(sizes), Some(angles)] = own {
                sizes
                    .iter_mut()
                    .zip(angles)
                    .for_each(|(size, angle)| uncouples(size, angle));
            }
        }
        for (all, floor) in all.iter_mut().zip(&floors) {
            match (&mut *all, floor) {
                (Some(lines), Some((floor, said))) => floor.shapes(said, &self.decibels, lines),
                // It has what its other one gave it, and no floor to be heard over.
                _ => *all = None,
            }
        }
        all
    }
}

/// §4.3.5 inverse coupling
fn uncouples(size: &mut f32, angle: &mut f32) {
    let (m, a) = (*size, *angle);
    (*size, *angle) = match (m > 0.0, a > 0.0) {
        (true, true) => (m, m - a),
        (true, false) => (m + a, m),
        (false, true) => (m, m + a),
        (false, false) => (m - a, m),
    };
}

/// §4.3.8 overlap_add: from the middle of one block to that of the next, whose first quarter ends where the last one of the other begins.
fn laps(before: &[f32], next: &[f32]) -> Vec<f32> {
    let count = (before.len() + next.len()) / 2;
    let own = |at: usize| before.get(at).copied().unwrap_or(0.0);
    // How far the next one begins behind the middle of the other, or before that.
    let other = |at: usize| {
        let at = (at + next.len() / 2).checked_sub(before.len() / 2);
        at.and_then(|at| next.get(at)).copied().unwrap_or(0.0)
    };
    (0..count).map(|at| own(at) + other(at)).collect()
}

/// §4.2.2 Identification header: samples a second, channels, and the sizes of the blocks as powers of two.
fn identified(packet: &[u8]) -> Option<(u32, usize, [u32; 2])> {
    let mut bits = header(packet, 1)?;
    bits.take(32).filter(|version| *version == 0)?;
    let channels = bits.take(8).filter(|count| *count > 0)? as usize;
    let rate = bits.take(32).filter(|rate| *rate > 0)?;
    for _ in 0..3 {
        bits.take(32)?;
    }
    let sizes = [bits.take(4)?, bits.take(4)?];
    let is_one = sizes.iter().all(|of| (6..=13).contains(of)) && sizes[0] <= sizes[1];
    (is_one && bits.flag()?).then_some((rate, channels, sizes))
}
