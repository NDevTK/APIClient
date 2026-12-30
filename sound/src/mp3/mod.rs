//! Layer III of ISO/IEC 11172-3 and 13818-3, and of the lower rates that are called MPEG 2.5: MP3. Written after minimp3 by lieff, which is in the public
//! domain, in our own words and without its processor code.

mod frequency;
mod huffman;
mod side;
mod stereo;
mod synthesis;
mod tables;

use crate::bits::Bits;
use crate::{Sound, Wrong};

/// How many frequencies a granule has, and how many samples come of them.
const LINES: usize = 576;
const BANDS: usize = 32;
/// Of each band.
const STEPS: usize = LINES / BANDS;
/// "main_data_begin" goes back no further, in bytes.
const RESERVOIR: usize = 511;

type Lines = [f32; LINES];

/// §2.4.2.3 The header of a frame.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Header {
    is_first: bool,
    /// Which of the nine rates it has, from 11025 on: three of each version.
    pace: usize,
    is_mono: bool,
    /// How two channels are one: by their sum and difference, or by one and what each has of it.
    is_sum: bool,
    is_shared: bool,
    has_check: bool,
}

impl Header {
    fn read(bytes: &[u8]) -> Result<Header, Wrong> {
        let four = bytes.first_chunk::<4>().ok_or(Wrong::Broken)?;
        let head = u32::from_be_bytes(*four);
        let (version, layer, rate) = (head >> 19 & 3, head >> 17 & 3, head >> 10 & 3);
        if head >> 21 != 0x7FF || version == 1 || rate == 3 || layer == 0 {
            return Err(Wrong::Broken);
        }
        if layer != 1 {
            return Err(Wrong::Unknown("layers I and II"));
        }
        let mode = head >> 6 & 3;
        Ok(Header {
            is_first: version == 3,
            pace: rate as usize + [0, 0, 3, 6][version as usize],
            is_mono: mode == 3,
            is_sum: mode == 1 && head >> 5 & 1 == 1,
            is_shared: mode == 1 && head >> 4 & 1 == 1,
            has_check: head >> 16 & 1 == 0,
        })
    }

    fn rate(&self) -> u32 {
        [44100, 48000, 32000][self.pace % 3] >> (2 - self.pace / 3)
    }

    fn channels(&self) -> usize {
        if self.is_mono { 1 } else { 2 }
    }

    fn granules(&self) -> usize {
        if self.is_first { 2 } else { 1 }
    }
}

/// What stays of a channel from one granule to the next.
#[derive(Clone)]
struct Channel {
    /// The second half of what each band had, of which nine samples say the other nine.
    overlap: [f32; LINES / 2],
    synthesis: synthesis::History,
}

impl Default for Channel {
    fn default() -> Channel {
        Channel {
            overlap: [0.0; LINES / 2],
            synthesis: synthesis::History::default(),
        }
    }
}

#[derive(Clone, Default)]
pub struct Mp3 {
    /// The last bytes that the frames before had and that this one may begin with.
    reservoir: Vec<u8>,
    channels: [Channel; 2],
}

impl Mp3 {
    pub fn new() -> Mp3 {
        Mp3::default()
    }

    /// The next frame comes from another place.
    pub fn resets(&mut self) {
        *self = Mp3::default();
    }

    /// The samples of a frame. One that begins in a frame that is not here is silent.
    pub fn decode(&mut self, frame: &[u8]) -> Result<Sound, Wrong> {
        let header = Header::read(frame)?;
        let mut bits = Bits::new(&frame[4..]);
        bits.skip(if header.has_check { 16 } else { 0 });
        let side = side::Side::read(&mut bits, &header)?;
        let own = frame.get(4 + bits.at() / 8..).ok_or(Wrong::Broken)?;
        let from = self.reservoir.len().checked_sub(side.begins);
        let mut main = self.reservoir.split_off(from.unwrap_or(0));
        main.extend_from_slice(own);
        let mut samples = vec![Vec::with_capacity(2 * LINES); header.channels()];
        let mut bits = Bits::new(&main);
        let mut places = [[0; 40]; 2];
        for granule in &side.granules[..header.granules()] {
            let mut lines = [[0.0; LINES]; 2];
            if from.is_some() {
                for (channel, own) in granule[..header.channels()].iter().enumerate() {
                    let ends = bits.at() + own.length;
                    let is_right = channel == 1;
                    let places = &mut places[channel];
                    let scales = own.scales(&mut bits, &header, is_right, places);
                    huffman::lines(&mut bits, own, &scales, ends, &mut lines[channel]);
                    bits.goes_to(ends);
                }
                stereo::splits(&header, &mut lines, granule, &mut places[1]);
            }
            for (channel, samples) in samples.iter_mut().enumerate() {
                let (own, lines) = (&mut self.channels[channel], &mut lines[channel]);
                frequency::to_bands(&header, &granule[channel], lines, &mut own.overlap);
                own.synthesis.makes(lines, samples);
            }
        }
        let rest = bits
            .at()
            .div_ceil(8)
            .max(main.len().saturating_sub(RESERVOIR));
        self.reservoir = main.split_off(rest.min(main.len()));
        Ok(Sound {
            rate: header.rate(),
            channels: samples,
        })
    }
}

/// 2 to the power of a number of quarters.
fn quarters(count: i32) -> f32 {
    const PARTS: [f32; 4] = [1.0, 1.189_207_1, std::f32::consts::SQRT_2, 1.681_792_9];
    let whole = (count.div_euclid(4) + 127).clamp(0, 254) as u32;
    f32::from_bits(whole << 23) * PARTS[count.rem_euclid(4) as usize]
}
