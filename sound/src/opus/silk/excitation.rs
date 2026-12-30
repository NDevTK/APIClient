//! RFC 6716 §4.2.7.8 Excitation: how many pulses each sample of a frame has.

use super::tables as t;
use crate::opus::range::Range;

/// How many samples a block has whose pulses are counted together.
const BLOCK: usize = 16;

/// Those of a frame of so many samples. `kind`: whether it is active and has a voice, and whether its offset is the high one.
pub fn read(range: &mut Range<'_>, (signal, is_high): (usize, bool), count: usize) -> Vec<i32> {
    let blocks = count.div_ceil(BLOCK);
    // §4.2.7.8.1 Rate Level
    let rate = range.symbol(&t::RATES[signal >> 1], 8);
    // §4.2.7.8.2 Pulses per Shell Block, each with how many bits its samples have behind that.
    let sums: Vec<(usize, u32)> = (0..blocks)
        .map(|_| {
            let mut sum = range.symbol(&t::PULSES[rate], 8);
            let mut low = 0;
            while sum == 17 {
                low += 1;
                // With ten there may be no more.
                sum = range.symbol(&t::PULSES[9][usize::from(low == 10)..], 8);
            }
            (sum, low)
        })
        .collect();
    let mut all = vec![0i32; blocks * BLOCK];
    for (block, (sum, _)) in all.as_chunks_mut::<BLOCK>().0.iter_mut().zip(&sums) {
        halves(range, *sum, 0, block);
    }
    // §4.2.7.8.4 LSB Decoding
    for (block, (_, low)) in all.as_chunks_mut::<BLOCK>().0.iter_mut().zip(&sums) {
        for own in block {
            for _ in 0..*low {
                *own = 2 * *own + range.symbol(&t::LOW_BITS, 8) as i32;
            }
        }
    }
    // §4.2.7.8.5 Sign Decoding
    let signs = &t::SIGNS[2 * signal + usize::from(is_high)];
    for (block, (sum, low)) in all.as_chunks_mut::<BLOCK>().0.iter_mut().zip(&sums) {
        if *sum == 0 && *low == 0 {
            continue;
        }
        let likely = [signs[(*sum).min(6)], 0];
        for own in block.iter_mut().filter(|own| **own != 0) {
            if range.symbol(&likely, 8) == 0 {
                *own = -*own;
            }
        }
    }
    all.truncate(count);
    all
}

/// §4.2.7.8.3 Pulse Location Decoding: how many of them are in the first half, and so on until each has its place. `half`: how often it was halved.
fn halves(range: &mut Range<'_>, sum: usize, half: usize, to: &mut [i32]) {
    if sum == 0 {
        return;
    }
    if let [one] = to {
        *one = sum as i32;
        return;
    }
    // The codes of so many pulses stand behind those of fewer, each of which has one more than it has pulses.
    let from = (sum + 2) * (sum - 1) / 2;
    let first = range.symbol(&t::HALVES[half][from..], 8);
    let (left, right) = to.split_at_mut(to.len() / 2);
    halves(range, first, half + 1, left);
    halves(range, sum - first, half + 1, right);
}
