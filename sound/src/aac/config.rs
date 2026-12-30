//! ISO/IEC 14496-3 §1.6 "Interface to ISO/IEC 14496-1": what the container says of a stream, and §4.5.1.2 of its channels.

use crate::Wrong;
use crate::bits::Bits;

pub const RATES: [u32; 13] = [
    96000, 88200, 64000, 48000, 44100, 32000, 24000, 22050, 16000, 12000, 11025, 8000, 7350,
];

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Config {
    pub rate: u32,
    /// The row of the tables that a rate has.
    pub row: usize,
    /// "channelConfiguration", or the program that says it.
    pub channels: usize,
    pub program: Option<Program>,
    /// "sbrPresentFlag": the samples a second of what is made of twice as many bands, 0 where the container says that there is no such thing, and none where it
    /// leaves that to the frames.
    pub doubled: Option<u32>,
    /// "psPresentFlag" in the same way: one channel is made two.
    pub widened: Option<bool>,
}

/// §4.4.1.1 program_config_element(): which elements a stream has, in the order of the channels.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Program {
    /// Before, beside and behind the listener: whether each is a pair, and its tag.
    pub places: [Vec<(bool, u8)>; 3],
    pub low: Vec<u8>,
}

fn rate(bits: &mut Bits<'_>) -> Result<u32, Wrong> {
    match bits.take(4) {
        15 => Ok(bits.take(24)),
        at => RATES.get(at as usize).copied().ok_or(Wrong::Broken),
    }
}

/// §4.5.1.1 "sampling_frequency" to the index of the tables: the nearest of these.
fn row(rate: u32) -> usize {
    const FROM: [u32; 11] = [
        92017, 75132, 55426, 46009, 37566, 27713, 23004, 18783, 13856, 11502, 9391,
    ];
    FROM.iter().take_while(|from| rate < **from).count()
}

fn kind(bits: &mut Bits<'_>) -> u32 {
    match bits.take(5) {
        31 => 32 + bits.take(6),
        kind => kind,
    }
}

impl Config {
    pub fn new(rate: u32, channels: usize) -> Config {
        Config {
            rate,
            row: row(rate),
            channels,
            program: None,
            doubled: None,
            widened: None,
        }
    }

    /// §1.6.2.1 AudioSpecificConfig.
    pub fn read(bytes: &[u8]) -> Result<Config, Wrong> {
        const LC: u32 = 2;
        const DOUBLED: u32 = 5;
        const WIDENED: u32 = 29;
        let mut bits = Bits::new(bytes);
        let mut is = kind(&mut bits);
        let mut own = Config::new(rate(&mut bits)?, bits.take(4) as usize);
        let is_first = matches!(is, DOUBLED | WIDENED);
        if is_first {
            own.widened = (is == WIDENED).then_some(true);
            own.doubled = Some(rate(&mut bits)?);
            is = kind(&mut bits);
        }
        if is != LC {
            return Err(Wrong::Unknown("an object type of AAC that is not LC"));
        }
        if bits.flag() {
            return Err(Wrong::Unknown("frames of 960 samples"));
        }
        if bits.flag() {
            bits.skip(14);
        }
        bits.skip(1);
        if own.channels == 0 {
            own.program = Some(Program::read(&mut bits));
        }
        // §1.6.5 the same said behind all, which a decoder without them passes over.
        let behind = |bits: &mut Bits<'_>, mark: u32| {
            let is_there = bits.peek(11) == mark && bits.at() + 11 < bytes.len() * 8;
            bits.skip(if is_there { 11 } else { 0 });
            is_there
        };
        if !is_first && behind(&mut bits, 0x2B7) && kind(&mut bits) == DOUBLED {
            own.doubled = Some(0);
            if bits.flag() {
                own.doubled = Some(rate(&mut bits)?);
                own.widened = behind(&mut bits, 0x548).then(|| bits.flag());
            }
        }
        match bits.is_over() || own.rate == 0 || own.channels > 7 {
            true => Err(Wrong::Broken),
            false => Ok(own),
        }
    }

    /// How many channels its elements have.
    pub fn count(&self) -> usize {
        let own = Program::of(self.channels);
        self.program.as_ref().unwrap_or(&own).count()
    }
}

impl Program {
    /// §1.6.3.4 "channelConfiguration": that which such a number stands for.
    pub fn of(channels: usize) -> Program {
        /// Of each number how many pairs are before the listener, and what is behind: pairs, or one channel.
        const FRONT: [usize; 8] = [0, 0, 1, 1, 1, 1, 1, 2];
        let mut front = vec![(true, 0); FRONT[channels]];
        if channels != 2 {
            front.insert(0, (false, 0));
        }
        let behind = match channels {
            4 => vec![(false, 0)],
            5.. => vec![(true, 0)],
            _ => Vec::new(),
        };
        Program {
            places: [front, Vec::new(), behind],
            low: vec![0; usize::from(channels > 5)],
        }
    }

    pub fn read(bits: &mut Bits<'_>) -> Program {
        // The tag, the profile and the index of the rate.
        bits.skip(4 + 2 + 4);
        let counts = [bits.take(4), bits.take(4), bits.take(4)];
        let (low, data, coupled) = (bits.take(2), bits.take(3), bits.take(4));
        for more in [4, 4, 3] {
            if bits.flag() {
                bits.skip(more);
            }
        }
        let places = counts.map(|count| {
            let one = |_| (bits.flag(), bits.take(4) as u8);
            (0..count).map(one).collect()
        });
        let low = (0..low).map(|_| bits.take(4) as u8).collect();
        bits.skip(4 * data + 5 * coupled);
        bits.aligns();
        let comment = bits.take(8);
        bits.skip(8 * comment);
        Program { places, low }
    }

    fn count(&self) -> usize {
        let all = self.places.iter().flatten();
        all.map(|(is_pair, _)| 1 + usize::from(*is_pair))
            .sum::<usize>()
            + self.low.len()
    }
}
