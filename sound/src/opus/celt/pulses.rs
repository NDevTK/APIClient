//! RFC 6716 §4.3.4 Shape Decoding: the pulses of a part of a band, and how they are spread.

use crate::opus::range::Range;

/// §4.3.4.3 Spreading: as large as the count of pulses weighs, or none.
pub type Spread = Option<usize>;

/// The rows of U(n, k), by which V(n, k) = U(n, k) + U(n, k + 1) (`cwrs.c`).
struct Row(Vec<u32>);

impl Row {
    fn new(lines: usize, pulses: usize) -> Row {
        let mut row: Vec<u32> = (0..pulses + 2).map(|at| u32::from(at > 0)).collect();
        for _ in 1..lines {
            let mut before = row[0];
            for at in 1..row.len() {
                let own = row[at];
                row[at] = own.wrapping_add(before).wrapping_add(row[at - 1]);
                before = own;
            }
        }
        Row(row)
    }

    /// The one of a line less.
    fn steps_back(&mut self) {
        let mut own = 0;
        for at in 1..self.0.len() {
            let next = self.0[at].wrapping_sub(self.0[at - 1]).wrapping_sub(own);
            self.0[at - 1] = own;
            own = next;
        }
        *self.0.last_mut().expect("it has two") = own;
    }
}

/// §4.3.4.2 PVQ Decoding: as many pulses as this over the lines, each up or down.
fn placed(range: &mut Range<'_>, pulses: usize, lines: usize) -> Vec<i32> {
    let mut row = Row::new(lines, pulses);
    let all = row.0[pulses].wrapping_add(row.0[pulses + 1]);
    let mut index = range.uniform(all);
    let mut left = pulses;
    let mut to = Vec::with_capacity(lines);
    for _ in 0..lines {
        let half = row.0[left + 1];
        let is_down = index >= half;
        if is_down {
            index -= half;
        }
        let was = left;
        while row.0[left] > index {
            left -= 1;
        }
        index -= row.0[left];
        let own = (was - left) as i32;
        to.push(if is_down { -own } else { own });
        row.0.truncate(left + 2);
        row.steps_back();
    }
    to
}

/// Fills some lines that so many pulses are for, of which each part of `blocks` is of another moment. Which of these have any.
pub fn fills(
    range: &mut Range<'_>,
    pulses: usize,
    (spread, blocks): (Spread, usize),
    gain: f32,
    to: &mut [f32],
) -> u32 {
    let own = placed(range, pulses, to.len());
    let power: f32 = own.iter().map(|of| (of * of) as f32).sum();
    let gain = gain / power.sqrt();
    for (to, own) in to.iter_mut().zip(&own) {
        *to = *own as f32 * gain;
    }
    if let Some(spread) = spread.filter(|_| 2 * pulses < to.len()) {
        spreads(to, blocks, pulses * spread);
    }
    if blocks < 2 {
        return 1;
    }
    let parts = own.chunks_exact(own.len() / blocks).enumerate();
    let has_any = parts.map(|(at, part)| u32::from(part.iter().any(|of| *of != 0)) << at);
    has_any.sum()
}

/// §4.3.4.3 Spreading
fn spreads(all: &mut [f32], blocks: usize, weight: usize) {
    let count = all.len();
    let gain = count as f32 / (count + weight) as f32;
    let angle = f64::from(0.5 * gain * gain) * std::f64::consts::FRAC_PI_2;
    let [cosine, sine] = [math::cos(angle) as f32, math::sin(angle) as f32];
    let mut stride = 0;
    if count >= 8 * blocks {
        stride = 1;
        while (stride * stride + stride) * blocks + (blocks >> 2) < count {
            stride += 1;
        }
    }
    for part in all.chunks_exact_mut(count / blocks) {
        if stride > 0 {
            turns(part, stride, [sine, cosine]);
        }
        turns(part, 1, [cosine, sine]);
    }
}

/// Turns each two that are `stride` apart, from the first on and back.
fn turns(all: &mut [f32], stride: usize, [cosine, sine]: [f32; 2]) {
    let count = all.len();
    let mut one = |at: usize| {
        let (a, b) = (all[at], all[at + stride]);
        all[at + stride] = cosine * b + sine * a;
        all[at] = cosine * a - sine * b;
    };
    (0..count.saturating_sub(stride)).for_each(&mut one);
    (0..count.saturating_sub(2 * stride))
        .rev()
        .for_each(&mut one);
}

/// Makes the size of these lines this one.
pub fn sizes(all: &mut [f32], gain: f32) {
    let power: f32 = all.iter().map(|of| of * of).sum::<f32>() + 1e-15;
    let gain = gain / power.sqrt();
    all.iter_mut().for_each(|of| *of *= gain);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// V(n, k) counts all of them.
    #[test]
    fn there_are_as_many_as_can_be_placed() {
        fn count(lines: usize, pulses: i32) -> u32 {
            match lines {
                0 => u32::from(pulses == 0),
                _ => (-pulses..=pulses)
                    .map(|own| count(lines - 1, pulses - own.abs()))
                    .sum(),
            }
        }
        for lines in 2..6 {
            for pulses in 1..6 {
                let row = Row::new(lines, pulses);
                assert_eq!(
                    row.0[pulses] + row.0[pulses + 1],
                    count(lines, pulses as i32)
                );
                let mut less = Row::new(lines, pulses);
                less.steps_back();
                assert_eq!(less.0, Row::new(lines - 1, pulses).0, "{lines} {pulses}");
            }
        }
    }
}
