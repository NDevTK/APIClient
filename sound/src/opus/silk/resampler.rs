//! From the pace of a voice to 48000 samples a second, as RFC 6716's reference code does it (`silk/resampler*.c`), so that the samples are those that all others have.

use super::fixed::{rounds, times_word};
use super::tables::{UP_FIRST, UP_SECOND};

#[derive(Clone)]
pub struct Resampler {
    /// How many samples a millisecond comes with, and how many of them wait.
    pace: usize,
    waits: Vec<i16>,
    delay: usize,
    filters: [[i32; 3]; 2],
    /// The last ones of twice as many.
    last: [i16; 8],
}

impl Resampler {
    pub fn new(pace: usize) -> Resampler {
        // `delay_matrix_dec`
        let delay = match pace {
            8 => 0,
            12 => 4,
            _ => 7,
        };
        Resampler {
            pace,
            waits: vec![0; delay],
            delay,
            filters: [[0; 3]; 2],
            last: [0; 8],
        }
    }

    /// The samples of these, of which there are whole milliseconds.
    pub fn makes(&mut self, from: &[i16]) -> Vec<i16> {
        let mut all = std::mem::take(&mut self.waits);
        all.extend(from);
        self.waits = all.split_off(all.len() - self.delay);
        let mut to = Vec::with_capacity(from.len() / self.pace * 48);
        // The first millisecond is made alone, and then ten at once, by which the places between two samples are rounded.
        let (first, rest) = all.split_at(self.pace);
        for part in [first].into_iter().chain(rest.chunks(10 * self.pace)) {
            self.part(part, &mut to);
        }
        to
    }

    fn part(&mut self, from: &[i16], to: &mut Vec<i16>) {
        let mut doubled = self.last.to_vec();
        for own in from {
            for (filter, by) in self.filters.iter_mut().zip(&UP_FIRST) {
                doubled.push(doubles(filter, by, *own));
            }
        }
        // `invRatio_Q16`: how far the next sample is, rounded up.
        let step = ((self.pace << 17).div_ceil(48)) as u32;
        let end = (2 * from.len() as u32) << 16;
        let mut at = 0;
        while at < end {
            let part = (((at & 0xFFFF) * 12) >> 16) as usize;
            let own = &doubled[(at >> 16) as usize..][..8];
            let [first, second] = [UP_SECOND[part], UP_SECOND[11 - part]];
            let by = first.into_iter().chain(second.into_iter().rev());
            let sum: i32 = own
                .iter()
                .zip(by)
                .map(|(own, by)| i32::from(*own) * by)
                .sum();
            to.push(rounds(sum.into(), 15).clamp(-32768, 32767) as i16);
            at += step;
        }
        self.last.copy_from_slice(&doubled[doubled.len() - 8..]);
    }
}

/// `silk_resampler_private_up2_HQ`: one of the two samples that come of one.
fn doubles(state: &mut [i32; 3], by: &[i32; 3], own: i16) -> i16 {
    let mut own = i32::from(own) << 10;
    for (at, (state, by)) in state.iter_mut().zip(by).enumerate() {
        let apart = own.wrapping_sub(*state);
        let more = times_word(apart, *by as i16);
        // The last one stands less one, as it is above a half.
        let more = if at == 2 {
            apart.wrapping_add(more)
        } else {
            more
        };
        let next = state.wrapping_add(more);
        *state = own.wrapping_add(more);
        own = next;
    }
    rounds(own.into(), 10).clamp(-32768, 32767) as i16
}
