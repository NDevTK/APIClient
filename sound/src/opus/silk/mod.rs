//! RFC 6716 §4.2 SILK Decoder: the voices of a frame, one or two of them, at 48000 samples a second.

mod excitation;
mod fixed;
mod lsf;
mod resampler;
mod tables;
mod voice;

use super::range::Range;
use fixed::{rounds, times_word};
use resampler::Resampler;
use tables as t;
use voice::{After, Voice};

pub struct Silk {
    voices: Vec<Voice>,
    resamplers: Vec<Resampler>,
    /// §4.2.8 Stereo Unmixing: the weights of the frame before, and the last two samples of the middle and of the side.
    weights: [i32; 2],
    before: [[i16; 2]; 2],
    /// The side was not there in the frame before.
    is_middle_alone: bool,
}

impl Silk {
    pub fn new() -> Silk {
        Silk {
            voices: Vec::new(),
            resamplers: Vec::new(),
            weights: [0; 2],
            before: [[0; 2]; 2],
            is_middle_alone: false,
        }
    }

    /// Its voices are so many from now on, and have so many samples in a millisecond.
    fn becomes(&mut self, count: usize, pace: usize) {
        let was = self.voices.len();
        if self.voices.first().is_none_or(|of| of.pace() != pace) {
            self.voices = vec![Voice::new(pace); count];
            // What the resamplers have is of another pace.
            self.resamplers = vec![Resampler::new(pace); 2];
        }
        self.voices.resize_with(count, || Voice::new(pace));
        if count == 2 && was == 1 {
            self.weights = [0; 2];
            self.before[1] = [0; 2];
            self.resamplers[1] = self.resamplers[0].clone();
        }
    }

    /// The samples of a frame of so many milliseconds, of each of its channels.
    pub fn decode(
        &mut self,
        range: &mut Range<'_>,
        count: usize,
        pace: usize,
        millis: usize,
    ) -> Vec<Vec<i16>> {
        let was = self.voices.len();
        self.becomes(count, pace);
        let (frames, parts) = (millis.div_ceil(20), if millis == 10 { 2 } else { 4 });
        // §4.2.3 Header Bits and §4.2.4 Per-Frame LBRR Flags
        let mut active = [[false; 3]; 2];
        let mut again = [false; 2];
        for (active, again) in active.iter_mut().zip(&mut again).take(count) {
            for own in &mut active[..frames] {
                *own = range.bit(1);
            }
            *again = range.bit(1);
        }
        let again = again.map(|has_some| match (has_some, frames) {
            (false, _) => 0,
            (true, 1) => 1,
            (true, _) => range.symbol(t::LATER[frames - 2], 8) + 1,
        });
        self.passes(range, again, frames, parts);
        // From two channels to one the second goes on with what the middle has.
        let heard = if was == 2 { 2 } else { count };
        let mut all = vec![Vec::new(); heard];
        for frame in 0..frames {
            let own = self.frame(range, [active[0][frame], active[1][frame]], frame, parts);
            for (channel, all) in all.iter_mut().enumerate() {
                let own = own.get(channel).unwrap_or(&own[0]);
                all.extend(self.resamplers[channel].makes(own));
            }
        }
        all
    }

    /// §4.2.5 LBRR Frames: they are there for a packet that was lost, and none is lost here.
    fn passes(&self, range: &mut Range<'_>, again: [usize; 2], frames: usize, parts: usize) {
        let mut lags = [None; 2];
        for frame in 0..frames {
            for (channel, voice) in self.voices.iter().enumerate() {
                if again[channel] >> frame & 1 == 0 {
                    continue;
                }
                if channel == 0 && self.voices.len() == 2 {
                    weights(range);
                    if again[1] >> frame & 1 == 0 {
                        range.symbol(&t::MIDDLE_ALONE, 8);
                    }
                }
                let is_behind = frame > 0 && again[channel] >> (frame - 1) & 1 == 1;
                let after = if is_behind {
                    After::Frame
                } else {
                    After::Nothing
                };
                voice.skips(&mut lags[channel], range, after, parts);
            }
        }
    }

    /// §4.2.6 Regular SILK Frames: the next of each channel.
    fn frame(
        &mut self,
        range: &mut Range<'_>,
        active: [bool; 2],
        frame: usize,
        parts: usize,
    ) -> Vec<Vec<i16>> {
        let is_two = self.voices.len() == 2;
        let weights = if is_two { weights(range) } else { [0; 2] };
        // §4.2.7.2 Mid-Only Flag
        let is_alone = is_two && !active[1] && range.symbol(&t::MIDDLE_ALONE, 8) == 1;
        if is_two && !is_alone && self.is_middle_alone {
            self.voices[1].rests();
        }
        let after = if frame == 0 {
            After::Nothing
        } else {
            After::Frame
        };
        let middle = self.voices[0].frame(range, active[0], after, parts);
        if !is_two {
            self.is_middle_alone = false;
            return vec![self.delayed(0, middle)];
        }
        let side = match is_alone {
            true => vec![0; middle.len()],
            false => {
                let after = match after {
                    After::Frame if self.is_middle_alone => After::Silence,
                    after => after,
                };
                self.voices[1].frame(range, active[1], after, parts)
            }
        };
        self.is_middle_alone = is_alone;
        self.unmixes(middle, side, weights)
    }

    /// The samples behind the last two of the frame before, without its own last ones.
    fn joined(&mut self, channel: usize, own: Vec<i16>) -> Vec<i16> {
        let mut all = self.before[channel].to_vec();
        all.extend(own);
        self.before[channel].copy_from_slice(&all[all.len() - 2..]);
        all
    }

    /// A sample later, as it is with two channels.
    fn delayed(&mut self, channel: usize, own: Vec<i16>) -> Vec<i16> {
        let mut all = self.joined(channel, own);
        all.pop();
        all.remove(0);
        all
    }

    /// §4.2.8 Stereo Unmixing
    fn unmixes(&mut self, middle: Vec<i16>, side: Vec<i16>, weights: [i32; 2]) -> Vec<Vec<i16>> {
        let phase = 8 * self.voices[0].pace();
        let part = (1 << 16) / phase as i32;
        let steps: [i32; 2] = std::array::from_fn(|at| {
            let more = (weights[at] - self.weights[at]) as i16;
            rounds(i64::from(more) * i64::from(part), 16) as i32
        });
        let mut own = std::mem::replace(&mut self.weights, weights);
        let [middle, side] = [self.joined(0, middle), self.joined(1, side)];
        let mut all = vec![
            Vec::with_capacity(side.len()),
            Vec::with_capacity(side.len()),
        ];
        for (at, near) in middle.windows(3).enumerate() {
            own = match at < phase {
                true => [own[0] + steps[0], own[1] + steps[1]],
                false => weights,
            };
            let near = [near[0], near[1], near[2]].map(i32::from);
            let low = (near[0] + near[2] + 2 * near[1]) << 9;
            let sum = (i32::from(side[at + 1]) << 8)
                + times_word(low, own[0] as i16)
                + times_word(near[1] << 11, own[1] as i16);
            let side = rounds(sum.into(), 8).clamp(-32768, 32767) as i32;
            for (all, own) in all.iter_mut().zip([near[1] + side, near[1] - side]) {
                all.push(own.clamp(-32768, 32767) as i16);
            }
        }
        all
    }
}

/// §4.2.7.1 Stereo Prediction Weights, with 13 bits behind the point.
fn weights(range: &mut Range<'_>) -> [i32; 2] {
    let both = range.symbol(&t::STEREO, 8);
    let [first, second] = [both / 5, both % 5].map(|high| {
        let at = 3 * high + range.symbol(&t::ONE_OF_3, 8);
        let [low, next] = [at, at + 1].map(|at| i32::from(t::STEREO_WEIGHTS[at]));
        let step = times_word(next - low, 6554);
        low + step * (2 * range.symbol(&t::ONE_OF_5, 8) as i32 + 1)
    });
    [first - second, second]
}
