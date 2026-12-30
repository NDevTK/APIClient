//! AAC of ISO/IEC 14496-3, of the profiles LC, HE and HE v2.

mod config;
mod ps;
mod sbr;
mod stream;
mod tables;
mod window;

pub use config::{Config, Program};

use crate::bits::Bits;
use crate::mdct::Mdct;
use crate::{Sound, Wrong};
use ps::Ps;
use sbr::Sbr;
use sbr::bank::Bank;
use stream::{Band, Info, LITTLE, Stream, quarters};

/// How many lines a frame has, and how many samples come of them.
const LINES: usize = 1024;

/// The element that a channel is of: whether it is a pair, one alone or the low one, and its tag.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Element {
    Single(u8),
    Pair(u8),
    Low(u8),
}

/// What stays of an element from one frame to the next.
#[derive(Default)]
struct Kept {
    overlaps: [window::Overlap; 2],
    more: Sbr,
    wide: Option<Box<Ps>>,
}

/// An element of a frame, and where the bits of its upper bands are, and whether a check stands before these.
struct Part {
    of: Element,
    streams: Vec<Stream>,
    more: Option<(usize, bool)>,
}

pub struct Aac {
    config: Config,
    transforms: [Mdct; 2],
    shapes: window::Shapes,
    /// Which element each channel is of, in the order in which they were first.
    elements: Vec<(Element, Kept)>,
    /// What makes twice as many bands of the sound, once a frame or the container said that there are.
    bank: Option<Bank>,
    noise: Noise,
}

/// Any numbers, of which nobody hears which they are.
#[derive(Clone, Copy)]
struct Noise(u32);

/// Where the noise of each band of each group begins, where that has any.
type Seeds = [[Option<Noise>; 51]; 8];

impl Noise {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        self.0.cast_signed() as f32
    }
}

impl Aac {
    pub fn new(config: Config) -> Aac {
        Aac {
            config,
            transforms: [Mdct::new(LINES), Mdct::new(LITTLE)],
            shapes: window::Shapes::new(),
            elements: Vec::new(),
            bank: None,
            noise: Noise(0x1F2E_3D4C),
        }
    }

    /// The next frame comes from another place.
    pub fn resets(&mut self) {
        self.elements.clear();
    }

    /// §4.4.2.1 raw_data_block().
    pub fn decode(&mut self, frame: &[u8]) -> Result<Sound, Wrong> {
        let mut bits = Bits::new(frame);
        let mut parts: Vec<Part> = Vec::new();
        loop {
            let (is, is_over) = (bits.take(3), bits.is_over());
            // Some writers leave the end away.
            if is == 7 || is_over {
                break;
            }
            let tag = bits.peek(4) as u8;
            let mut part = |of: Element, streams: Vec<Stream>| {
                parts.push(Part {
                    of,
                    streams,
                    more: None,
                });
            };
            match is {
                0 | 3 => {
                    bits.skip(4);
                    let mut own = Stream::read(&mut bits, self.config.row, None)?;
                    self.fills_noise(&mut own, None);
                    let of = if is == 0 {
                        Element::Single(tag)
                    } else {
                        Element::Low(tag)
                    };
                    part(of, vec![own]);
                }
                1 => {
                    bits.skip(4);
                    part(Element::Pair(tag), self.pair(&mut bits)?);
                }
                2 => return Err(Wrong::Unknown("coupled channels of AAC")),
                // Data of somebody else.
                4 => {
                    bits.skip(4);
                    let is_aligned = bits.flag();
                    let mut count = bits.take(8);
                    count += if count == 255 { bits.take(8) } else { 0 };
                    if is_aligned {
                        bits.aligns();
                    }
                    bits.skip(8 * count);
                }
                5 => {
                    let program = Program::read(&mut bits);
                    if self.config.channels == 0 {
                        self.config.program = Some(program);
                    }
                }
                _ => {
                    let mut count = bits.take(4);
                    if count == 15 {
                        count = 14 + bits.take(8);
                    }
                    /// "EXT_SBR_DATA", and that with a check before it.
                    const BANDS: [u32; 2] = [13, 14];
                    let ends = bits.at() + 8 * count as usize;
                    if let Some(last) = parts.last_mut()
                        && let Some(at) = BANDS.iter().position(|of| *of == bits.peek(4))
                        && count > 0
                    {
                        last.more = Some((bits.at() + 4, at == 1));
                    }
                    bits.goes_to(ends);
                }
            }
            if bits.is_over() {
                return Err(Wrong::Broken);
            }
        }
        let has_more = match self.config.doubled {
            Some(rate) => rate > 0,
            None => parts.iter().any(|part| part.more.is_some()),
        };
        if has_more && self.bank.is_none() {
            self.bank = Some(Bank::new());
        }
        let is_half = self.config.doubled == Some(self.config.rate);
        let there = parts.into_iter().map(|part| {
            let of = part.of;
            (of, self.sounds(part, frame, is_half))
        });
        let there = there.collect();
        let channels = self.orders(there);
        match channels.is_empty() {
            true => Err(Wrong::Broken),
            false => Ok(Sound {
                rate: match self.bank.is_some() && !is_half {
                    true => 2 * self.config.rate,
                    false => self.config.rate,
                },
                channels,
            }),
        }
    }

    /// §4.4.2.1 channel_pair_element().
    fn pair(&mut self, bits: &mut Bits<'_>) -> Result<Vec<Stream>, Wrong> {
        let row = self.config.row;
        let is_common = bits.flag();
        let mut info = None;
        // Which bands are a sum and a difference, and whether each has said that of itself.
        let mut sums = [[false; 51]; 8];
        let mut is_said = false;
        if is_common {
            let own = Info::read(bits, row)?;
            info = Some(own);
            match bits.take(2) {
                0 => {}
                1 => {
                    is_said = true;
                    for group in &mut sums[..own.count] {
                        group[..own.bands].fill_with(|| bits.flag());
                    }
                }
                2 => sums = [[true; 51]; 8],
                _ => return Err(Wrong::Broken),
            }
        }
        let mut left = Stream::read(bits, row, info)?;
        let mut right = Stream::read(bits, row, info)?;
        let same = is_common.then_some(&sums);
        let seeds = self.fills_noise(&mut left, None);
        self.fills_noise(&mut right, same.map(|sums| (sums, &seeds)));
        // §4.6.8 "Joint coding".
        let edges = right.info.edges();
        for (group, windows) in right.info.grouped() {
            for (band, edge) in edges.windows(2).take(right.info.bands).enumerate() {
                let is_sum = is_common && sums[group][band];
                let (is, place) = right.bands[group][band];
                let is_plain = |is: Band| matches!(is, Band::Zero | Band::Coded(_));
                let is_pair =
                    is_plain(is) && is_plain(left.bands[group.min(left.bands.len() - 1)][band].0);
                for window in windows.clone() {
                    let range = window * LITTLE + usize::from(edge[0])
                        ..window * LITTLE + usize::from(edge[1]);
                    let lines = left.lines[range.clone()]
                        .iter_mut()
                        .zip(&mut right.lines[range]);
                    if let Band::Shared(is_turned) = is {
                        let size = quarters(-i32::from(place));
                        let by = if is_turned ^ (is_said && is_sum) {
                            -size
                        } else {
                            size
                        };
                        lines.for_each(|(left, right)| *right = *left * by);
                    } else if is_sum && is_pair {
                        for (left, right) in lines {
                            (*left, *right) = (*left + *right, *left - *right);
                        }
                    }
                }
            }
        }
        Ok(vec![left, right])
    }

    /// §4.6.13 Perceptual noise substitution. Where the left channel of a pair has noise in a band that the two share, it is the same: `sums` says which and
    /// the numbers by which that begins.
    fn fills_noise(&mut self, own: &mut Stream, same: Option<(&[[bool; 51]; 8], &Seeds)>) -> Seeds {
        let mut seeds = [[None; 51]; 8];
        let edges = own.info.edges();
        for (group, windows) in own.info.grouped() {
            for (band, edge) in edges.windows(2).take(own.info.bands).enumerate() {
                let (Band::Noise, loudness) = own.bands[group][band] else {
                    continue;
                };
                let left = same.filter(|(sums, _)| sums[group][band]);
                let left = left.and_then(|(_, seeds)| seeds[group][band]);
                let mut noise = left.unwrap_or(self.noise);
                seeds[group][band] = Some(noise);
                for window in windows.clone() {
                    let range = usize::from(edge[0])..usize::from(edge[1]);
                    let lines = &mut own.lines[window * LITTLE..][range];
                    lines.fill_with(|| noise.next());
                    let all: f32 = lines.iter().map(|of| of * of).sum();
                    let by = quarters(loudness.into()) / all.sqrt();
                    lines.iter_mut().for_each(|of| *of *= by);
                }
                if left.is_none() {
                    self.noise = noise;
                }
            }
        }
        seeds
    }

    /// The samples of the channels of an element.
    fn sounds(&mut self, part: Part, frame: &[u8], is_half: bool) -> Vec<Vec<f32>> {
        const LOUD: f32 = 1.0 / 32768.0;
        let Part { of, streams, more } = part;
        let at = self.elements.iter().position(|(is, _)| *is == of);
        let at = at.unwrap_or_else(|| {
            self.elements.push((of, Kept::default()));
            self.elements.len() - 1
        });
        let own = &mut self.elements[at].1;
        // `sbr` counts by samples of 16 bits, as the standard does.
        let scale = if self.bank.is_some() { 1.0 } else { LOUD };
        let channels = own.overlaps.iter_mut().zip(streams);
        let sounds = channels.map(|(overlap, mut stream)| {
            stream.shapes();
            let (info, lines) = (&stream.info, &stream.lines);
            overlap.makes(&self.transforms, &self.shapes, info, lines, scale)
        });
        let sounds: Vec<Vec<f32>> = sounds.collect();
        let Some(bank) = &self.bank else {
            return sounds;
        };
        // A sound of one channel may be made two by any frame of it, so that it is two from the first on.
        let is_wide = self.config.count() == 1 && self.config.widened != Some(false);
        if is_wide && own.wide.is_none() {
            own.wide = Some(Box::new(Ps::new()));
        }
        let Kept {
            more: all, wide, ..
        } = own;
        let sides = more.and_then(|(at, has_check)| {
            let mut bits = Bits::new(frame);
            bits.goes_to(at);
            let how = (2 * self.config.rate, sounds.len() == 2, has_check);
            let extends = |bits: &mut Bits<'_>, _: usize| {
                if let Some(wide) = wide {
                    wide.reads(bits);
                }
            };
            all.reads(&mut bits, how, extends).ok()
        });
        let sides = sides.unwrap_or_default();
        let columns = sounds.iter().enumerate();
        let columns = columns.map(|(at, samples)| all.columns(bank, at, samples, sides.get(at)));
        let mut columns: Vec<_> = columns.collect();
        if let (Some(wide), [one]) = (wide, &columns[..]) {
            columns = wide.splits(one).into();
        }
        let joined = columns.iter().zip(&mut all.synthesis);
        let joined = joined.map(|(columns, synthesis)| {
            let mut all = Vec::with_capacity(2 * LINES);
            for column in &columns[..sbr::COLUMNS] {
                synthesis.joins(bank, column, is_half, &mut all);
            }
            all.iter_mut().for_each(|of| *of *= LOUD);
            all
        });
        joined.collect()
    }

    /// The channels in the order of the program, whose elements are taken as they come: left, right, the middle, the low one, and then those beside and
    /// behind. One that did not come is silent.
    fn orders(&self, mut there: Vec<(Element, Vec<Vec<f32>>)>) -> Vec<Vec<f32>> {
        let count = there.first().map_or(0, |(_, all)| all[0].len());
        let own = Program::of(self.config.channels);
        let program = self.config.program.as_ref().unwrap_or(&own);
        let mut takes = |is_one: fn(Element) -> bool, channels: usize| {
            let at = there.iter().position(|(of, _)| is_one(*of));
            let own = at.map(|at| there.remove(at).1);
            own.unwrap_or_else(|| vec![vec![0.0; count]; channels])
        };
        let (mut left, mut middle, mut rest) = (Vec::new(), Vec::new(), Vec::new());
        let places = program.places.iter().enumerate();
        let places = places.flat_map(|(place, all)| all.iter().map(move |of| (place, of.0)));
        for (place, is_pair) in places {
            let own = match is_pair {
                true => takes(|of| matches!(of, Element::Pair(_)), 2),
                false => takes(|of| matches!(of, Element::Single(_)), 1),
            };
            // Of several pairs before the listener the last is the outermost.
            let to = match is_pair {
                true if place == 0 => {
                    rest.append(&mut left);
                    &mut left
                }
                true if left.is_empty() => &mut left,
                false if middle.is_empty() => &mut middle,
                _ => &mut rest,
            };
            to.extend(own);
        }
        for _ in &program.low {
            middle.extend(takes(|of| matches!(of, Element::Low(_)), 1));
        }
        // One that was made two has no middle.
        left.into_iter().chain(middle).chain(rest).collect()
    }
}
