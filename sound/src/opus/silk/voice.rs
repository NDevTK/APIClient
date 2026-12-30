//! RFC 6716 §4.2.7 SILK Frame Contents and §4.2.7.9 SILK Frame Reconstruction: one channel of a voice. What the text has as numbers with a part is here in whole
//! ones, as in the reference code, since its samples are those that all others have.

use super::excitation;
use super::fixed::{divided, fraction, inverse, rounds, times_word};
use super::lsf::{self, TAPS, Taps};
use super::tables as t;
use crate::opus::range::Range;

/// What is known of a frame before it is read.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum After {
    /// Its numbers are those that differ from the frame's before it.
    Frame,
    /// It is the first one.
    Nothing,
    /// The channel was silent in the frame before.
    Silence,
}

/// 20 ms of a sound at 16000 samples a second.
const MEMORY: usize = 320;
/// How many samples a subframe has at the most, and how many there are.
const LONG: usize = 80;
const PARTS: usize = 4;

#[derive(Clone)]
pub struct Voice {
    /// Samples in a millisecond: 8, 12 or 16.
    pace: usize,
    gain: i32,
    /// §4.2.7.4: previous_log_gain.
    log_gain: i32,
    last: Option<Taps>,
    /// The lag of the frame before, where that had a voice.
    lag: Option<i32>,
    /// The last samples, and those that go into the filter once more, over the gain.
    heard: Vec<i16>,
    filter: [i32; TAPS],
}

/// What is read of a frame.
struct Read {
    kind: (usize, bool),
    gains: [usize; PARTS],
    lsf: lsf::Indices,
    between: i32,
    pitch: Option<Pitch>,
    seed: i32,
    pulses: Vec<i32>,
}

struct Pitch {
    lags: [i32; PARTS],
    taps: [&'static [i8; 5]; PARTS],
    scale: i32,
}

impl Voice {
    pub fn new(pace: usize) -> Voice {
        Voice {
            pace,
            gain: 65536,
            log_gain: 10,
            last: None,
            lag: None,
            heard: vec![0; 20 * pace],
            filter: [0; TAPS],
        }
    }

    pub fn pace(&self) -> usize {
        self.pace
    }

    /// It was silent for a while (§4.2.7.9.1).
    pub fn rests(&mut self) {
        *self = Voice {
            gain: self.gain,
            ..Voice::new(self.pace)
        };
    }

    fn is_wide(&self) -> bool {
        self.pace == 16
    }

    fn read(&mut self, range: &mut Range<'_>, is_active: bool, after: After, parts: usize) -> Read {
        // §4.2.7.3 Frame Type
        let kind = range.symbol(&t::KINDS[usize::from(is_active)], 8) + 2 * usize::from(is_active);
        let (signal, is_high) = (kind / 2, kind % 2 == 1);
        // §4.2.7.4 Subframe Gains
        let mut gains = [0; PARTS];
        for (at, own) in gains[..parts].iter_mut().enumerate() {
            *own = match at == 0 && after != After::Frame {
                true => 8 * range.symbol(&t::GAINS[signal], 8) + range.symbol(&t::ONE_OF_8, 8),
                false => range.symbol(&t::GAIN_STEPS, 8),
            };
        }
        let is_voiced = signal == 2;
        let lsf = lsf::read(range, self.is_wide(), is_voiced);
        let between = match parts == PARTS {
            true => range.symbol(&t::LSF_WEIGHTS, 8) as i32,
            false => 4,
        };
        let pitch = is_voiced.then(|| self.pitch(range, after, parts));
        if !is_voiced {
            self.lag = None;
        }
        // §4.2.7.7 Linear Congruential Generator (LCG) Seed
        let seed = range.symbol(&t::ONE_OF_4, 8) as i32;
        let pulses = excitation::read(range, (signal, is_high), 5 * parts * self.pace);
        Read {
            kind: (signal, is_high),
            gains,
            lsf,
            between,
            pitch,
            seed,
            pulses,
        }
    }

    /// §4.2.7.6 Long-Term Prediction (LTP) Parameters
    fn pitch(&mut self, range: &mut Range<'_>, after: After, parts: usize) -> Pitch {
        let pace = self.pace as i32;
        let last = self.lag.filter(|_| after == After::Frame);
        let step = last.map(|last| (last, range.symbol(&t::LAG_STEPS, 8) as i32));
        let lag = match step {
            Some((last, step @ 1..)) => last + step - 9,
            _ => {
                let low: &[u8] = match pace {
                    8 => &t::ONE_OF_4,
                    12 => &t::ONE_OF_6,
                    _ => &t::ONE_OF_8,
                };
                let high = range.symbol(&t::LAGS, 8) as i32 * (pace / 2);
                high + range.symbol(low, 8) as i32
            }
        };
        self.lag = Some(lag);
        let which = 2 * usize::from(pace != 8) + usize::from(parts == PARTS);
        let contour = t::CONTOUR_LAGS[which][range.symbol(t::CONTOURS[which], 8)];
        let lags = contour.map(|of| (2 * pace + lag + i32::from(of)).clamp(2 * pace, 18 * pace));
        // §4.2.7.6.2 LTP Filter Coefficients
        let periodicity = range.symbol(&t::PERIODICITIES, 8);
        let mut taps = [&t::LTP_TAPS[0][0]; PARTS];
        for own in &mut taps[..parts] {
            *own = &t::LTP_TAPS[periodicity][range.symbol(t::LTP_FILTERS[periodicity], 8)];
        }
        // §4.2.7.6.3 LTP Scaling Parameter
        let scale = match after == After::Nothing {
            true => [15565, 12288, 8192][range.symbol(&t::LTP_SCALES, 8)],
            false => 15565,
        };
        Pitch { lags, taps, scale }
    }

    /// Passes over a frame that is there for one that was lost (§4.2.5).
    pub fn skips(&self, lag: &mut Option<i32>, range: &mut Range<'_>, after: After, parts: usize) {
        let mut own = Voice {
            lag: *lag,
            ..Voice::new(self.pace)
        };
        own.read(range, true, after, parts);
        *lag = own.lag;
    }

    /// The samples of the next frame, of so many subframes.
    pub fn frame(
        &mut self,
        range: &mut Range<'_>,
        is_active: bool,
        after: After,
        parts: usize,
    ) -> Vec<i16> {
        let read = self.read(range, is_active, after, parts);
        let gains = self.gains(&read.gains[..parts], after != After::Frame);
        let next = lsf::frequencies(&read.lsf, self.is_wide());
        let last = lsf::filter(&next, self.is_wide());
        let between = self.last.filter(|_| read.between < 4);
        let first =
            between.map(|of| lsf::filter(&lsf::between(&of, &next, read.between), self.is_wide()));
        self.last = Some(next);
        self.sounds(&read, &gains, (first, last))
    }

    /// §4.2.7.4 Subframe Gains, with 16 bits behind the point.
    fn gains(&mut self, read: &[usize], is_alone: bool) -> Vec<i32> {
        let mut all = Vec::with_capacity(PARTS);
        for (at, own) in read.iter().enumerate() {
            let own = *own as i32;
            let last = self.log_gain;
            let next = match at == 0 && is_alone {
                true => own.max(last - 16),
                false => (2 * own - 16).max(last + own - 4),
            };
            self.log_gain = next.clamp(0, 63);
            let log = ((0x1D_1C71 * i64::from(self.log_gain)) >> 16) as i32 + 2090;
            // `silk_log2lin`, whose sum has another order where it is large.
            let (whole, part) = (1 << (log.min(3967) >> 7), log.min(3967) & 127);
            let part = part + times_word(part * (128 - part), -174);
            all.push(match log < 2048 {
                true => whole + ((whole * part) >> 7),
                false => whole + (whole >> 7) * part,
            });
        }
        all
    }

    /// §4.2.7.8.6 Reconstructing the Excitation, with 14 bits behind the point.
    fn excited(read: &Read) -> Vec<i32> {
        // Table 53
        let offset = match read.kind {
            (2, false) => 32,
            (2, true) => 100,
            (_, false) => 100,
            (_, true) => 240,
        };
        let mut seed = read.seed;
        let one = |own: &i32| {
            seed = seed.wrapping_mul(196_314_165).wrapping_add(907_633_515);
            let of = (own << 14) - own.signum() * (80 << 4) + (offset << 4);
            let of = if seed < 0 { -of } else { of };
            seed = seed.wrapping_add(*own);
            of
        };
        read.pulses.iter().map(one).collect()
    }

    /// §4.2.7.9 SILK Frame Reconstruction: `filters`, that of the first half, where it is another, and the last one.
    fn sounds(&mut self, read: &Read, gains: &[i32], filters: (Option<Taps>, Taps)) -> Vec<i16> {
        let (long, taps) = (5 * self.pace, if self.is_wide() { 16 } else { 10 });
        let excited = Voice::excited(read);
        let memory = self.heard.len();
        // The residual over the gain, with 15 bits behind the point, whose first ones are of what was heard before.
        let mut residual = [0i32; MEMORY + PARTS * LONG];
        for (part, (gain, excited)) in gains.iter().zip(excited.chunks_exact(long)).enumerate() {
            let begins = part * long;
            let filter = filters
                .0
                .as_ref()
                .filter(|_| part < 2)
                .unwrap_or(&filters.1);
            let filter = &filter[..taps];
            let changes = (*gain != self.gain).then(|| divided(self.gain, *gain, 16));
            self.gain = *gain;
            if let Some(by) = changes {
                self.filter = self.filter.map(|of| fraction(by, of));
            }
            let own = match &read.pitch {
                None => excited.to_vec(),
                Some(pitch) => {
                    let (lag, end) = (pitch.lags[part] as usize, memory + begins);
                    if part == 0 || part == 2 && filters.0.is_some() {
                        let from = end - lag - taps - 2;
                        let heard = &self.heard[from..];
                        let mut white = vec![0; heard.len()];
                        lsf::residual(filter, heard, &mut white);
                        let mut by = inverse(*gain, 47);
                        if part == 0 {
                            by = times_word(by, pitch.scale as i16) << 2;
                        }
                        for (to, own) in residual[end - lag - 2..end].iter_mut().zip(&white[taps..])
                        {
                            *to = times_word(by, *own as i16);
                        }
                    } else if let Some(by) = changes {
                        let all = &mut residual[end - lag - 2..end];
                        all.iter_mut().for_each(|of| *of = fraction(by, *of));
                    }
                    let mut to = Vec::with_capacity(long);
                    for (at, own) in (end..).zip(excited) {
                        let before = residual[at - lag - 2..=at - lag + 2].iter().rev();
                        let sum = before.zip(pitch.taps[part]).fold(2i32, |all, (of, tap)| {
                            all.wrapping_add(times_word(*of, i16::from(*tap) << 7))
                        });
                        let own = own.wrapping_add(sum << 1);
                        residual[at] = own << 1;
                        to.push(own);
                    }
                    to
                }
            };
            let mut sound = [0i32; TAPS + LONG];
            sound[..TAPS].copy_from_slice(&self.filter);
            let sound = &mut sound[..TAPS + long];
            lsf::sounds(filter, &own, sound);
            let gain = gain >> 6;
            self.heard.extend(
                sound[TAPS..]
                    .iter()
                    .map(|of| rounds(fraction(*of, gain).into(), 8).clamp(-32768, 32767) as i16),
            );
            self.filter.copy_from_slice(&sound[long..]);
        }
        let own = self.heard[memory..].to_vec();
        self.heard.drain(..own.len());
        own
    }
}
